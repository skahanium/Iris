//! 插件运行时（M6-8C）：**每插件一线程一运行时**，宿主 API 全异步带超时。
//!
//! 设计要点（契约见 `docs/plugins.md` §7）：
//! - 运行时线程独占 `rquickjs` 的 `Runtime` 与 `Context`；宿主线程从不进入 JS。
//! - 宿主 → 插件：`invoke` 走通道，插件线程在事件循环里处理，调用方不持任何锁等待。
//! - 插件 → 宿主：`iris.call(method, params)` 返回 Promise；真正的 `HostApi::call`
//!   在独立线程执行，结果经通道回到插件线程再 resolve / reject（超时由运行时裁决）。
//! - 停用：置取消标志 + 发 Stop；QuickJS 的中断回调让死循环也能被打断；线程 join 后
//!   回收（不留运行时与线程），贡献随实例一起从活动表移除。

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvError, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rquickjs::{
    Context, Ctx, Exception, Function, Module, Object, Persistent, Promise, Runtime, Value,
};

use crate::bridge::{HostApi, HostCallError, HostRequest};
use crate::loader::{PluginLoader, PluginResolver};

/// `iris.call` 的默认超时。
pub const DEFAULT_CALL_TIMEOUT: Duration = Duration::from_secs(10);

/// 激活（入口模块求值 + `activate()`）的默认超时。
pub const DEFAULT_ACTIVATE_TIMEOUT: Duration = Duration::from_secs(10);

/// 一次 `iris.on` 回调的期限（`plugins.md` §6：「单次期限 1 s」）。
const EVENT_HANDLER_DEADLINE_MS: u64 = 1000;

/// 没有 invoke 期限在身时，推进一圈微任务队列的临时期限（M6-8G 复核）。
const MICROTASK_DRAIN_DEADLINE_MS: u64 = 1000;

/// 一次激活的静态描述（来自已准入的 manifest 与宿主路径）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ContributionSet {
    pub commands: Vec<String>,
    pub renderers: Vec<String>,
    pub slots: Vec<String>,
    pub events: Vec<String>,
}

/// 事件邮箱的一条：最新载荷 + 合并计数（`coalesced` = 被并入这条的旧事件数）。
struct EventEntry {
    payload: serde_json::Value,
    coalesced: u64,
}

/// 一个插件实例的事件邮箱与计数（M6-8G）。邮箱**按事件名合并**：每个已订阅事件名
/// 最多一条「最新载荷 + 合并计数」，故上限 = 该插件订阅的事件名数。
#[derive(Default)]
struct EventShare {
    mailbox: HashMap<String, EventEntry>,
    stats: EventStats,
}

/// 插件事件投递的计数（M6-8G）。
///
/// `delivered` = 已交付给回调的次数；`handler_errors` / `handler_timeouts` 是回调抛错 /
/// 超过单次 1 s 期限的次数（只计数，不影响宿主与其他订阅）；`coalesced` = 被合并的
/// 重复事件总数。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EventStats {
    pub delivered: u64,
    pub handler_errors: u64,
    pub handler_timeouts: u64,
    pub coalesced: u64,
}

/// 插件用 `iris.on(name, handler)` 注册的回调表（按事件名分组）。
type HandlerMap = Rc<RefCell<HashMap<String, Vec<Persistent<Function<'static>>>>>>;

/// 一个插件的运行时激活参数。
#[derive(Debug, Clone)]
pub struct PluginSpec {
    pub plugin_id: String,
    /// 插件目录（`plugins/<id>/`）；模块导入的根，解析后不得逃逸。
    pub plugin_root: PathBuf,
    /// 入口文件（必须在 `plugin_root` 内，`.js` / `.mjs`）。
    pub entry: PathBuf,
    /// 该插件声明的贡献：随实例存亡，停用即撤回。
    pub contributions: ContributionSet,
}

/// 运行时错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginRuntimeError {
    AlreadyActive(String),
    NotActive(String),
    InvalidSpec(String),
    /// 入口模块求值 / `activate()` 失败（含语法错误与异常）。
    Activation(String),
    /// 宿主 API 调用或 invoke 超时。
    Timeout,
    /// 停用（或取消）赢得了终态。
    Cancelled,
    /// 插件 JS 抛错 / 返回了无法序列化的值。
    Plugin(String),
    /// 入口模块没有导出 `invoke`。
    InvokeUnavailable(String),
}

impl std::fmt::Display for PluginRuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AlreadyActive(id) => write!(f, "插件已在运行：{id}"),
            Self::NotActive(id) => write!(f, "插件未激活：{id}"),
            Self::InvalidSpec(msg) => write!(f, "激活参数非法：{msg}"),
            Self::Activation(msg) => write!(f, "插件激活失败：{msg}"),
            Self::Timeout => write!(f, "插件调用超时"),
            Self::Cancelled => write!(f, "插件已停用，调用被取消"),
            Self::Plugin(msg) => write!(f, "插件抛出错误：{msg}"),
            Self::InvokeUnavailable(id) => write!(f, "插件未导出 invoke：{id}"),
        }
    }
}

impl std::error::Error for PluginRuntimeError {}

/// 运行时的消息协议。
pub(crate) enum ToPlugin {
    /// 宿主 API 的结果（在独立线程执行完）。
    HostResult {
        call_id: u64,
        result: Result<serde_json::Value, HostCallError>,
    },
    /// M6-8G：有事件进了邮箱（或旧事件被合并）——唤醒插件线程投递；不携带事件本体
    /// （本体在共享邮箱里，按事件名合并）。
    EventPump,
    /// 宿主调用插件导出的 `invoke(method, params)`。
    Invoke {
        method: String,
        params: serde_json::Value,
        /// 绝对截止时刻（epoch ms；0 = 不设期限）。
        deadline_ms: u64,
        /// M6-8G：发出时的取消代际（排队中被取消的 invoke 直接以 `Cancelled` 回绝）。
        generation: u64,
        reply: SyncSender<Result<serde_json::Value, PluginRuntimeError>>,
    },
    Stop,
}

type PendingMap = Rc<RefCell<HashMap<u64, PendingCall>>>;

struct PendingCall {
    resolve: Persistent<Function<'static>>,
    reject: Persistent<Function<'static>>,
    deadline: Instant,
}

struct Instance {
    tx: Sender<ToPlugin>,
    cancel: Arc<AtomicBool>,
    /// M6-8G：在途 invoke 的取消代际（撤权 / 禁用时由宿主推进；见
    /// [`PluginHost::cancel_inflight_invokes`]）。它只打断当前这次 invoke，不拆运行时。
    invoke_cancel: Arc<AtomicU64>,
    join: Option<JoinHandle<()>>,
    contributions: ContributionSet,
    starting: bool,
    /// M6-8G：事件邮箱（按事件名合并，有界）与投递计数。
    events: Arc<Mutex<EventShare>>,
    /// 是否已有一次待处理的 `EventPump`（避免每事件一条消息撑大通道）。
    event_pump: Arc<AtomicBool>,
}

/// 插件宿主：管理全部激活实例（每插件一个线程 + 一个 QuickJS 运行时）。
pub struct PluginHost {
    api: Arc<dyn HostApi>,
    call_timeout: Duration,
    activate_timeout: Duration,
    inner: Mutex<HostInner>,
}

#[derive(Default)]
struct HostInner {
    active: HashMap<String, Instance>,
}

impl PluginHost {
    pub fn new(api: Arc<dyn HostApi>) -> Self {
        Self {
            api,
            call_timeout: DEFAULT_CALL_TIMEOUT,
            activate_timeout: DEFAULT_ACTIVATE_TIMEOUT,
            inner: Mutex::new(HostInner::default()),
        }
    }

    /// 宿主 API 调用的默认超时（`iris.call` 的期限）。
    pub fn with_call_timeout(mut self, timeout: Duration) -> Self {
        self.call_timeout = timeout;
        self
    }

    /// 激活（入口模块求值 + `activate()`）的等待上限。
    pub fn with_activate_timeout(mut self, timeout: Duration) -> Self {
        self.activate_timeout = timeout;
        self
    }

    /// 激活一个插件：起线程、建运行时、求值入口模块并调用其导出的 `activate()`。
    ///
    /// 激活是**异步就绪**的等待：调用方会阻塞到就绪或超时；插件代码永远在它自己的线程里跑。
    pub fn activate(&self, spec: PluginSpec) -> Result<(), PluginRuntimeError> {
        if spec.plugin_id.is_empty() {
            return Err(PluginRuntimeError::InvalidSpec("plugin_id 为空".into()));
        }
        let root = spec
            .plugin_root
            .canonicalize()
            .map_err(|e| PluginRuntimeError::InvalidSpec(format!("插件目录不可读：{e}")))?;
        let entry = spec
            .entry
            .canonicalize()
            .map_err(|e| PluginRuntimeError::InvalidSpec(format!("entry 不可读：{e}")))?;
        if !entry.starts_with(&root) {
            return Err(PluginRuntimeError::InvalidSpec(
                "entry 逃逸出插件目录".into(),
            ));
        }
        if entry == root {
            return Err(PluginRuntimeError::InvalidSpec("entry 不是文件".into()));
        }
        // 防御层（manifest 准入已校验过一遍）：命令贡献必须落在 `<pluginId>.` 之下——
        // 宿主按「谁贡献了这个命令 ID」认领执行，无前缀的 ID 会冒充宿主或其他插件的命令。
        let prefix = format!("{}.", spec.plugin_id);
        if let Some(bad) = spec
            .contributions
            .commands
            .iter()
            .find(|id| !id.starts_with(&prefix))
        {
            return Err(PluginRuntimeError::InvalidSpec(format!(
                "命令贡献 {bad} 不带 `{prefix}` 前缀"
            )));
        }

        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.active.contains_key(&spec.plugin_id) {
            return Err(PluginRuntimeError::AlreadyActive(spec.plugin_id.clone()));
        }

        let plugin_id = spec.plugin_id.clone();
        let (tx, rx) = mpsc::channel::<ToPlugin>();
        let cancel = Arc::new(AtomicBool::new(false));
        // M6-8G：在途 invoke 的取消代际（只打断当前 invoke，不拆运行时）。
        let invoke_cancel = Arc::new(AtomicU64::new(0));
        // M6-8G：事件邮箱（按事件名合并，有界）与 pump 标记。
        let events = Arc::new(Mutex::new(EventShare::default()));
        let event_pump = Arc::new(AtomicBool::new(false));
        let thread_events = events.clone();
        let thread_event_pump = event_pump.clone();
        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<(), String>>(1);

        let spec = PluginSpec {
            plugin_id,
            plugin_root: root,
            entry,
            contributions: spec.contributions,
        };
        let contributions = spec.contributions.clone();
        let thread_spec = spec.clone();
        let api = self.api.clone();
        let thread_cancel = cancel.clone();
        let thread_invoke_cancel = invoke_cancel.clone();
        let thread_tx = tx.clone();
        let call_timeout = self.call_timeout;

        let join = std::thread::Builder::new()
            .name(format!("iris-plugin-{}", spec.plugin_id))
            .spawn(move || {
                runtime_thread(
                    thread_spec,
                    api,
                    thread_cancel,
                    thread_invoke_cancel,
                    rx,
                    thread_tx,
                    ready_tx,
                    call_timeout,
                    thread_events,
                    thread_event_pump,
                );
            })
            .map_err(|e| PluginRuntimeError::Activation(format!("无法启动插件线程：{e}")))?;

        inner.active.insert(
            spec.plugin_id.clone(),
            Instance {
                tx,
                cancel,
                invoke_cancel,
                join: Some(join),
                contributions,
                starting: true,
                events,
                event_pump,
            },
        );
        drop(inner);

        let ready = match ready_rx.recv_timeout(self.activate_timeout) {
            Ok(r) => r,
            Err(RecvTimeoutError::Timeout) => Err("__TIMEOUT__".to_string()),
            Err(RecvTimeoutError::Disconnected) => Err("插件线程提前退出".to_string()),
        };

        // join 不在 `inner` 锁内做：插件线程退出可能要等中断回调生效，期间
        // `contributions()` / `is_active()` / `deactivate()` 不该被阻塞。
        let (failed, join) = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            match ready {
                Ok(()) => {
                    match inner.active.get_mut(&spec.plugin_id) {
                        // 就绪前被并发停用：实例已不在，按取消处理，不谎报激活成功。
                        None => (None, None),
                        Some(inst) => {
                            inst.starting = false;
                            return Ok(());
                        }
                    }
                }
                Err(msg) => {
                    let inst = inner.active.remove(&spec.plugin_id);
                    match inst {
                        None => (Some(msg), None),
                        Some(mut inst) => {
                            inst.cancel.store(true, Ordering::SeqCst);
                            let _ = inst.tx.send(ToPlugin::Stop);
                            (Some(msg), inst.join.take())
                        }
                    }
                }
            }
        };
        if let Some(join) = join {
            let _ = join.join();
        }
        match failed {
            Some(msg) if msg == "__TIMEOUT__" => Err(PluginRuntimeError::Timeout),
            Some(msg) => Err(PluginRuntimeError::Activation(msg)),
            // `ready` 为 `Ok` 且实例已被并发停用：不会走到这里（上面已 return），
            // `Err` 分支实例缺失时线程已自行退出。
            None => Err(PluginRuntimeError::Cancelled),
        }
    }

    /// 停用：置取消、发 Stop、等线程结束并回收（撤回贡献 = 从活动表移除）。
    ///
    /// 同时取消该插件在宿主侧的全部在途调用（[`HostApi::cancel_plugin`]）：插件线程停下
    /// 不等于宿主线程里的长任务停下——契约要求停用后不留「仍在跑的在途调用」。
    pub fn deactivate(&self, plugin_id: &str) -> Result<(), PluginRuntimeError> {
        let inst = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            inner.active.remove(plugin_id)
        };
        let Some(mut inst) = inst else {
            return Err(PluginRuntimeError::NotActive(plugin_id.to_string()));
        };
        inst.cancel.store(true, Ordering::SeqCst);
        // M6-8G：停用即清空邮箱——再激活是一个新实例，不重放旧事件。
        {
            let mut share = inst
                .events
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            share.mailbox.clear();
        }
        let _ = inst.tx.send(ToPlugin::Stop);
        self.api.cancel_plugin(plugin_id);
        if let Some(join) = inst.join.take() {
            let _ = join.join();
        }
        Ok(())
    }

    /// M6-8G：取消该插件在途的 invoke（渲染 / 插槽点击）。
    ///
    /// 与 [`Self::deactivate`] 不同：**不拆运行时、不撤贡献**，只推进取消代际。正在执行
    /// 的 JS 经中断回调被打断、正在等待的 promise 在下一轮看见取消；本次 invoke 返回
    /// [`PluginRuntimeError::Cancelled`]，之后的新调用不受影响。契约要求撤权 / 禁用时
    /// 取消在途的渲染调用（`docs/plugins.md` §6）。
    pub fn cancel_inflight_invokes(&self, plugin_id: &str) {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(inst) = inner.active.get(plugin_id) {
            inst.invoke_cancel.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// 停用全部（宿主要退场时调用；Drop 也会兜底）。
    pub fn deactivate_all(&self) {
        let ids: Vec<String> = {
            let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            inner.active.keys().cloned().collect()
        };
        for id in ids {
            let _ = self.deactivate(&id);
        }
    }

    pub fn is_active(&self, plugin_id: &str) -> bool {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner
            .active
            .get(plugin_id)
            .map(|i| !i.starting)
            .unwrap_or(false)
    }

    pub fn active_plugins(&self) -> Vec<String> {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut ids: Vec<String> = inner
            .active
            .iter()
            .filter(|(_, i)| !i.starting)
            .map(|(id, _)| id.clone())
            .collect();
        ids.sort();
        ids
    }

    /// 当前活动实例的贡献快照（停用后即不在其中：贡献随实例撤回）。
    pub fn contributions(&self) -> Vec<(String, ContributionSet)> {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut out: Vec<(String, ContributionSet)> = inner
            .active
            .iter()
            .filter(|(_, i)| !i.starting)
            .map(|(id, i)| (id.clone(), i.contributions.clone()))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// 某活动插件的贡献快照（不停用；未激活时为 `None`）。
    pub fn contributions_of(&self, plugin_id: &str) -> Option<ContributionSet> {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner
            .active
            .get(plugin_id)
            .filter(|i| !i.starting)
            .map(|i| i.contributions.clone())
    }

    /// M6-8G：向所有**已订阅**该事件名的活跃插件投递一条内核事件。
    ///
    /// 语义（`plugins.md` §6）：只投给 manifest 声明了该事件且实例活跃的插件；按事件名
    /// **合并**为「最新载荷 + 合并计数」，邮箱上限 = 已订阅事件名数；入队只做非阻塞更新，
    /// **不执行插件代码**（插件线程稍后由 `EventPump` 唤醒投递）。停用即清空，不重放。
    pub fn emit_event(&self, name: &str, payload: &serde_json::Value) {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        for inst in inner.active.values() {
            // 与 `is_active` 同口径：`starting` 的实例尚未激活，不进邮箱。
            if inst.starting || !inst.contributions.events.iter().any(|e| e == name) {
                continue;
            }
            {
                let mut share = inst
                    .events
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                match share.mailbox.get_mut(name) {
                    Some(entry) => {
                        entry.payload = payload.clone();
                        entry.coalesced = entry.coalesced.saturating_add(1);
                        share.stats.coalesced = share.stats.coalesced.saturating_add(1);
                    }
                    None => {
                        // 事件名必是 manifest 已声明的订阅（邮箱键受此约束 ⇒ 有界）。
                        share.mailbox.insert(
                            name.to_string(),
                            EventEntry {
                                payload: payload.clone(),
                                coalesced: 0,
                            },
                        );
                    }
                }
            }
            // 已有待处理的 EventPump 就不再重复发（消息通道也不会被事件洪泛撑大）。
            if !inst.event_pump.swap(true, Ordering::SeqCst) {
                let _ = inst.tx.send(ToPlugin::EventPump);
            }
        }
    }

    /// M6-8G：某插件的投递计数（`delivered` / `handler_errors` / `handler_timeouts` / `coalesced`）。
    pub fn event_stats(&self, plugin_id: &str) -> Option<EventStats> {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let inst = inner.active.get(plugin_id)?;
        let share = inst
            .events
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Some(share.stats)
    }

    /// 调用插件导出的 `invoke(method, params)`（默认超时 = `call_timeout`）。
    pub fn invoke(
        &self,
        plugin_id: &str,
        method: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, PluginRuntimeError> {
        self.invoke_with_timeout(plugin_id, method, params, self.call_timeout)
    }

    /// 同上，显式指定超时。超时后调用方立刻得到 `Timeout`；迟到结果被丢弃。
    pub fn invoke_with_timeout(
        &self,
        plugin_id: &str,
        method: &str,
        params: serde_json::Value,
        timeout: Duration,
    ) -> Result<serde_json::Value, PluginRuntimeError> {
        let (tx, generation) = {
            let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let inst = inner
                .active
                .get(plugin_id)
                .filter(|i| !i.starting)
                .ok_or_else(|| PluginRuntimeError::NotActive(plugin_id.to_string()))?;
            (inst.tx.clone(), inst.invoke_cancel.load(Ordering::SeqCst))
        };
        let (reply_tx, reply_rx) =
            mpsc::sync_channel::<Result<serde_json::Value, PluginRuntimeError>>(1);
        let deadline_ms = epoch_ms_now() + timeout.as_millis() as u64;
        let _ = tx.send(ToPlugin::Invoke {
            method: method.to_string(),
            params,
            deadline_ms,
            generation,
            reply: reply_tx,
        });
        // 调用方不在自己这边计时：期限由插件线程执行（中断回调 + settle 循环），线程总会回
        // 一个结果。若调用方也按 `timeout` 计时，插件 `await` 一个更长的宿主调用（长任务）时
        // 调用方会先拿到 TIMED_OUT，而宿主侧仍在执行。
        match reply_rx.recv() {
            Ok(result) => result,
            Err(RecvError) => Err(PluginRuntimeError::Cancelled),
        }
    }
}

impl Drop for PluginHost {
    fn drop(&mut self) {
        self.deactivate_all();
    }
}

fn epoch_ms_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// 运行时线程入口：建运行时 → 求值入口 → `activate()` → 事件循环 → 回收。
#[allow(clippy::too_many_arguments)]
fn runtime_thread(
    spec: PluginSpec,
    api: Arc<dyn HostApi>,
    cancel: Arc<AtomicBool>,
    invoke_cancel: Arc<AtomicU64>,
    rx: Receiver<ToPlugin>,
    to_plugin: Sender<ToPlugin>,
    ready_tx: SyncSender<Result<(), String>>,
    call_timeout: Duration,
    events: Arc<Mutex<EventShare>>,
    event_pump: Arc<AtomicBool>,
) {
    let mut ready_sent = false;
    let outcome = run_runtime(
        &spec,
        &api,
        &cancel,
        &invoke_cancel,
        &rx,
        &to_plugin,
        call_timeout,
        &events,
        &event_pump,
        &mut |result| {
            ready_sent = true;
            let _ = ready_tx.send(result);
        },
    );
    if !ready_sent {
        let _ = ready_tx.send(Err(match outcome {
            Ok(()) => "插件线程未就绪即退出".to_string(),
            Err(e) => e,
        }));
    }
}

#[allow(clippy::too_many_arguments)]
fn run_runtime(
    spec: &PluginSpec,
    api: &Arc<dyn HostApi>,
    cancel: &Arc<AtomicBool>,
    invoke_cancel: &Arc<AtomicU64>,
    rx: &Receiver<ToPlugin>,
    to_plugin: &Sender<ToPlugin>,
    call_timeout: Duration,
    events: &Arc<Mutex<EventShare>>,
    event_pump: &Arc<AtomicBool>,
    ready: &mut dyn FnMut(Result<(), String>),
) -> Result<(), String> {
    let rt = Runtime::new().map_err(|e| format!("Runtime::new 失败：{e}"))?;
    let cancel_for_interrupt = cancel.clone();
    // 停用钩子（deactivate()）有一段限时宽限：宽限期内不打断它，超时则照常打断。
    let grace_until = Arc::new(AtomicU64::new(0));
    let grace_for_interrupt = grace_until.clone();
    // 当前 invoke 的截止时刻（epoch ms；0 = 无）。到点即打断正在执行的 JS：同步死循环
    // 也逃不过 invoke 期限——否则超时后插件线程会一直空转到被停用。
    let invoke_deadline = Arc::new(AtomicU64::new(0));
    let deadline_for_interrupt = invoke_deadline.clone();
    // M6-8G：当前 invoke 的取消代际基线（`invoke_cancel.load() + 1`；0 = 无 invoke 在跑）。
    // 基线被推进（撤权 / 禁用）→ 中断当前 JS（同步死循环同样被打断）。
    let invoke_base = Arc::new(AtomicU64::new(0));
    let base_for_interrupt = invoke_base.clone();
    let gen_for_interrupt = invoke_cancel.clone();
    rt.set_interrupt_handler(Some(Box::new(move || {
        let base = base_for_interrupt.load(Ordering::SeqCst);
        if base != 0 && gen_for_interrupt.load(Ordering::SeqCst) + 1 != base {
            return true;
        }
        let at = deadline_for_interrupt.load(Ordering::SeqCst);
        if at != 0 && epoch_ms_now() >= at {
            return true;
        }
        if !cancel_for_interrupt.load(Ordering::SeqCst) {
            return false;
        }
        let grace = grace_for_interrupt.load(Ordering::SeqCst);
        if grace == 0 {
            return true;
        }
        epoch_ms_now() >= grace
    })));
    rt.set_loader(
        PluginResolver::new(spec.plugin_root.clone()),
        PluginLoader::new(spec.plugin_root.clone()),
    );
    // 粗略上限：防失控插件吃光内存（8 MiB 堆 + 1 MiB 栈）。
    rt.set_memory_limit(8 * 1024 * 1024);
    rt.set_max_stack_size(1024 * 1024);

    let ctx = Context::full(&rt).map_err(|e| format!("Context::full 失败：{e}"))?;

    let pending: PendingMap = Rc::new(RefCell::new(HashMap::new()));
    // M6-8G：`iris.on(event, handler)` 注册的回调（按事件名分组）。
    let handlers: HandlerMap = Rc::new(RefCell::new(HashMap::new()));

    // M6-8G：`ctx.with` 里可能在中途早退（入口求值失败 / activate 抛错 / 宿主 API 安装
    // 失败）。`iris.on` 注册的回调与未落定的宿主调用都是 Persistent——留在 `Handlers` /
    // `pending` 里就跨过了 `JS_FreeRuntime`，QuickJS 会断言 `gc_obj_list` 非空并 abort。
    // 因此把「清 Persistent」放进一个 Drop 守卫里，任何出口（含 `?` 早退）都会执行。
    struct ClearPersistents<'a> {
        pending: &'a PendingMap,
        handlers: &'a HandlerMap,
    }
    impl Drop for ClearPersistents<'_> {
        fn drop(&mut self) {
            self.handlers.borrow_mut().clear();
            // 这里的 `pending` 只在早退路径上还有内容（正常路径在 serve 之后已清空）。
            // 直接 drain 即可：运行时即将释放，迟到结果不会被观察。
            self.pending.borrow_mut().clear();
        }
    }

    let engine = ctx.with(|ctx| -> Result<(), String> {
        let _persistents = ClearPersistents {
            pending: &pending,
            handlers: &handlers,
        };
        install_globals(
            &ctx,
            spec,
            &pending,
            to_plugin,
            api,
            cancel,
            call_timeout,
            &invoke_deadline,
            &handlers,
        )
        .map_err(|e| format!("安装宿主 API 失败：{}", describe_error(&ctx, e)))?;
        // —— 入口模块：声明 + 求值 ——
        let source =
            std::fs::read_to_string(&spec.entry).map_err(|e| format!("entry 不可读：{e}"))?;
        let name = spec.entry.to_string_lossy().into_owned();
        let module = Module::declare(ctx.clone(), name.clone(), source)
            .map_err(|e| format!("入口模块声明失败：{}", describe_error(&ctx, e)))?;
        let (module, module_promise) = module
            .eval()
            .map_err(|e| format!("入口模块求值失败：{}", describe_error(&ctx, e)))?;

        // 求值期：入口模块可以调宿主 API（top-level await 等）。
        let mut backlog: Vec<ToPlugin> = Vec::new();
        settle_promise(
            &ctx,
            module_promise,
            &pending,
            rx,
            cancel,
            &mut backlog,
            None,
            None,
            &invoke_deadline,
        )
        .map_err(|e| format!("入口模块求值失败：{e}"))?;

        let namespace = module
            .namespace()
            .map_err(|e| format!("取入口模块导出失败：{}", describe_error(&ctx, e)))?;

        // —— 可选的 activate() ——
        if let Ok(activate) = namespace.get::<_, Function>("activate") {
            let iris_obj: Object = ctx
                .globals()
                .get("iris")
                .map_err(|e| format!("取宿主 API 对象失败：{e}"))?;
            let result: Result<Value, _> = activate.call((iris_obj,));
            let value =
                result.map_err(|e| format!("activate() 抛出：{}", describe_error(&ctx, e)))?;
            if let Some(promise) = value.as_promise().cloned() {
                settle_promise(
                    &ctx,
                    promise,
                    &pending,
                    rx,
                    cancel,
                    &mut backlog,
                    None,
                    None,
                    &invoke_deadline,
                )
                .map_err(|e| format!("activate() 失败：{e}"))?;
            }
        }

        // —— invoke 导出（可选）——
        let invoke = namespace
            .get::<_, Function>("invoke")
            .ok()
            .map(|f| Persistent::save(&ctx, f));
        // —— deactivate 导出（可选，尽力而为）——
        let deactivate_export = namespace
            .get::<_, Function>("deactivate")
            .ok()
            .map(|f| Persistent::save(&ctx, f));

        ready(Ok(()));

        // —— 事件循环 ——
        let outcome = serve(
            &ctx,
            invoke.as_ref(),
            &pending,
            rx,
            cancel,
            &mut backlog,
            call_timeout,
            &invoke_deadline,
            invoke_cancel,
            &invoke_base,
            &handlers,
            events,
            event_pump,
        );

        // 退出前：取消所有未完成的宿主调用（插件看到的拒绝原因是 CANCELLED），并清理持久引用。
        {
            let expired: Vec<PendingCall> = pending.borrow_mut().drain().map(|(_, v)| v).collect();
            for call in expired {
                reject_pending(&ctx, call, &call_cancelled(), &invoke_deadline);
            }
            drain_jobs_within(&ctx, &invoke_deadline);
        }
        // 停用导出：显式生命周期钩子，尽力而为（异常 / 未落定的 promise 不阻塞回收）。
        if let Some(deactivate_export) = deactivate_export
            && let Ok(f) = deactivate_export.restore(&ctx)
        {
            // 限时宽限（500ms）：允许钩子做收尾；超时仍由中断回调打断，停用不会无限等。
            grace_until.store(epoch_ms_now() + 500, Ordering::SeqCst);
            let _ = f.call::<_, Value>(());
            drain_jobs_within(&ctx, &invoke_deadline);
            // 停用钩子自己也可能发起宿主调用：同样取消并清掉，不能在运行时里留 Persistent。
            let extra: Vec<PendingCall> = pending.borrow_mut().drain().map(|(_, v)| v).collect();
            for call in extra {
                reject_pending(&ctx, call, &call_cancelled(), &invoke_deadline);
            }
            drain_jobs_within(&ctx, &invoke_deadline);
        }
        drop(invoke);
        drop(namespace);
        drop(module);

        outcome
    });
    drop(pending);
    drop(ctx);
    drop(rt);

    engine
}

/// 事件循环主函数：处理 host→plugin 的 invoke、宿主 API 结果与超时。
#[allow(clippy::too_many_arguments)]
fn serve<'js>(
    ctx: &Ctx<'js>,
    invoke: Option<&Persistent<Function<'static>>>,
    pending: &PendingMap,
    rx: &Receiver<ToPlugin>,
    cancel: &Arc<AtomicBool>,
    backlog: &mut Vec<ToPlugin>,
    call_timeout: Duration,
    invoke_deadline: &Arc<AtomicU64>,
    invoke_cancel: &Arc<AtomicU64>,
    invoke_base: &Arc<AtomicU64>,
    handlers: &HandlerMap,
    events: &Arc<Mutex<EventShare>>,
    event_pump: &Arc<AtomicBool>,
) -> Result<(), String> {
    loop {
        drain_jobs_within(ctx, invoke_deadline);
        if cancel.load(Ordering::SeqCst) {
            return Ok(());
        }
        // 先处理积压（settle 期间收到的消息）。
        let msg = if backlog.is_empty() {
            match rx.recv_timeout(next_wait(pending, call_timeout)) {
                Ok(m) => Some(m),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
        } else {
            Some(backlog.remove(0))
        };
        match msg {
            None => {
                expire_pending(ctx, pending, invoke_deadline);
            }
            Some(ToPlugin::Stop) => return Ok(()),
            Some(ToPlugin::EventPump) => {
                deliver_events(ctx, handlers, events, event_pump, invoke_deadline);
            }
            Some(ToPlugin::HostResult { call_id, result }) => {
                resolve_host_result(ctx, pending, call_id, result, invoke_deadline);
            }
            Some(ToPlugin::Invoke {
                method,
                params,
                deadline_ms,
                generation,
                reply,
            }) => {
                let result = handle_invoke(
                    ctx,
                    invoke,
                    &method,
                    params,
                    deadline_ms,
                    generation,
                    pending,
                    rx,
                    cancel,
                    backlog,
                    invoke_deadline,
                    invoke_cancel,
                    invoke_base,
                );
                let _ = reply.send(result);
            }
        }
    }
}

fn next_wait(pending: &PendingMap, default: Duration) -> Duration {
    let now = Instant::now();
    let earliest = pending
        .borrow()
        .values()
        .map(|p| p.deadline)
        .min()
        .unwrap_or(now + default);
    earliest
        .saturating_duration_since(now)
        .min(default)
        .max(Duration::from_millis(1))
}

fn expire_pending<'js>(ctx: &Ctx<'js>, pending: &PendingMap, invoke_deadline: &AtomicU64) {
    let now = Instant::now();
    let expired: Vec<u64> = pending
        .borrow()
        .iter()
        .filter(|(_, p)| p.deadline <= now)
        .map(|(id, _)| *id)
        .collect();
    let any = !expired.is_empty();
    for id in expired {
        if let Some(call) = pending.borrow_mut().remove(&id) {
            reject_pending(
                ctx,
                call,
                &HostCallError::new("TIMED_OUT", "宿主 API 调用超时"),
                invoke_deadline,
            );
        }
    }
    if any {
        drain_jobs_within(ctx, invoke_deadline);
    }
}

fn resolve_host_result<'js>(
    ctx: &Ctx<'js>,
    pending: &PendingMap,
    call_id: u64,
    result: Result<serde_json::Value, HostCallError>,
    invoke_deadline: &AtomicU64,
) {
    let Some(call) = pending.borrow_mut().remove(&call_id) else {
        return; // 已超时 / 已取消：迟到结果丢弃
    };
    match result {
        Ok(value) => {
            let resolved: Result<Value<'js>, _> = ctx.json_parse(value.to_string());
            match resolved {
                Ok(value) => {
                    let f = call.resolve.restore(ctx);
                    if let Ok(f) = f {
                        let _ = f.call::<_, ()>((value,));
                    }
                }
                Err(e) => {
                    reject_pending(
                        ctx,
                        call,
                        &HostCallError::new("HOST_ERROR", format!("宿主结果无法解析：{e}")),
                        invoke_deadline,
                    );
                }
            }
        }
        Err(err) => reject_pending(ctx, call, &err, invoke_deadline),
    }
    drain_jobs_within(ctx, invoke_deadline);
}

fn reject_pending<'js>(
    ctx: &Ctx<'js>,
    call: PendingCall,
    err: &HostCallError,
    invoke_deadline: &AtomicU64,
) {
    if let Some(err) = make_error(ctx, err)
        && let Ok(f) = call.reject.restore(ctx)
    {
        let _ = f.call::<_, ()>((err,));
    }
    drain_jobs_within(ctx, invoke_deadline);
}

/// 构造带结构化字段的 JS Error 对象：`code` 恒有；`reason` / `details` 仅宿主给出时挂上
/// （`reason` 取契约 §2 的拒绝词表，插件按词表分支，不解析 message）。
fn make_error<'js>(ctx: &Ctx<'js>, err: &HostCallError) -> Option<Value<'js>> {
    let factory: Function = ctx
        .eval::<Function, _>(
            r#"(code, message, reason, details) => {
                 const e = new Error(message);
                 e.code = code;
                 if (reason !== null) e.reason = reason;
                 if (details !== null) e.details = details;
                 return e;
               }"#,
        )
        .ok()?;
    let reason = match &err.reason {
        // `reason` 是裸词（如 `capability_not_granted`）：先序列化成 JSON 字符串字面量。
        Some(reason) => ctx.json_parse(serde_json::to_string(reason).ok()?).ok()?,
        None => Value::new_null(ctx.clone()),
    };
    let details = match &err.details {
        Some(details) => ctx.json_parse(details.to_string()).ok()?,
        None => Value::new_null(ctx.clone()),
    };
    factory
        .call::<_, Value>((
            err.code.to_string(),
            err.message.to_string(),
            reason,
            details,
        ))
        .ok()
}

fn describe_error(ctx: &Ctx, err: rquickjs::Error) -> String {
    if err.is_exception() {
        let value = ctx.catch();
        if let Some(ex) = value.as_exception() {
            let msg = ex.message().unwrap_or_default();
            match ex.stack() {
                Some(stack) => format!("{msg}\n{stack}"),
                None => msg,
            }
        } else if let Some(s) = value.as_string() {
            s.to_string().unwrap_or_else(|_| "异常".to_string())
        } else {
            "异常".to_string()
        }
    } else {
        err.to_string()
    }
}

/// M6-8G：在途 invoke 被取消后，把它尚未落定的宿主调用以 `CANCELLED` 拒绝并清空登记，
/// 避免取消之后的迟到结果再驱动 JS。
fn abort_pending<'js>(ctx: &Ctx<'js>, pending: &PendingMap, invoke_deadline: &AtomicU64) {
    let expired: Vec<PendingCall> = pending.borrow_mut().drain().map(|(_, v)| v).collect();
    for call in expired {
        reject_pending(
            ctx,
            call,
            &HostCallError::new("CANCELLED", "插件调用被取消"),
            invoke_deadline,
        );
    }
    drain_jobs_within(ctx, invoke_deadline);
}

/// 等一个 promise 落定；期间照常处理宿主 API 结果与 Stop（不能把事件循环堵死）。
#[allow(clippy::too_many_arguments)]
fn settle_promise<'js>(
    ctx: &Ctx<'js>,
    promise: Promise<'js>,
    pending: &PendingMap,
    rx: &Receiver<ToPlugin>,
    cancel: &Arc<AtomicBool>,
    backlog: &mut Vec<ToPlugin>,
    deadline: Option<Instant>,
    invoke_gen: Option<(&Arc<AtomicU64>, u64)>,
    invoke_deadline: &AtomicU64,
) -> Result<Value<'js>, String> {
    loop {
        if let Some(result) = promise.result::<Value>() {
            return match result {
                Ok(v) => Ok(v),
                Err(e) => Err(describe_error(ctx, e)),
            };
        }
        drain_jobs_within(ctx, invoke_deadline);
        if let Some(result) = promise.result::<Value>() {
            return match result {
                Ok(v) => Ok(v),
                Err(e) => Err(describe_error(ctx, e)),
            };
        }
        if cancel.load(Ordering::SeqCst) {
            return Err("插件已停用".to_string());
        }
        if let Some((generation, base)) = invoke_gen
            && generation.load(Ordering::SeqCst) + 1 != base
        {
            return Err("插件调用被取消".to_string());
        }
        // invoke 自身的期限只在「没有更晚的宿主调用在途」时裁决：插件 `await` 一个长任务
        // （如导出，期限 = 执行预算）时，外层 invoke 的默认期限不得先于它到期——否则调用方
        // 已拿到 TIMED_OUT，宿主侧却还在继续写盘。
        let host_call_in_flight = pending
            .borrow()
            .values()
            .any(|p| p.deadline > Instant::now());
        if !host_call_in_flight && deadline.is_some_and(|d| Instant::now() >= d) {
            return Err("超时".to_string());
        }
        let wait = next_wait(pending, Duration::from_millis(50));
        match rx.recv_timeout(wait) {
            Ok(ToPlugin::HostResult { call_id, result }) => {
                resolve_host_result(ctx, pending, call_id, result, invoke_deadline);
            }
            Ok(ToPlugin::Stop) => return Err("插件已停用".to_string()),
            Ok(other) => backlog.push(other),
            Err(RecvTimeoutError::Timeout) => expire_pending(ctx, pending, invoke_deadline),
            Err(RecvTimeoutError::Disconnected) => return Err("宿主已关闭".to_string()),
        }
        if let Some(result) = promise.result::<Value>() {
            return match result {
                Ok(v) => Ok(v),
                Err(e) => Err(describe_error(ctx, e)),
            };
        }
    }
}

/// 处理一次 host→plugin 的 `invoke`：调 `invoke(method, params)`，等待（可能为 promise 的）结果。
#[allow(clippy::too_many_arguments)]
fn handle_invoke<'js>(
    ctx: &Ctx<'js>,
    invoke: Option<&Persistent<Function<'static>>>,
    method: &str,
    params: serde_json::Value,
    deadline_ms: u64,
    generation: u64,
    pending: &PendingMap,
    rx: &Receiver<ToPlugin>,
    cancel: &Arc<AtomicBool>,
    backlog: &mut Vec<ToPlugin>,
    invoke_deadline: &Arc<AtomicU64>,
    invoke_cancel: &Arc<AtomicU64>,
    invoke_base: &Arc<AtomicU64>,
) -> Result<serde_json::Value, PluginRuntimeError> {
    let Some(invoke) = invoke else {
        return Err(PluginRuntimeError::InvokeUnavailable(method.to_string()));
    };
    // M6-8G：排队期间被取消（撤权 / 禁用）的 invoke 不再执行。
    if invoke_cancel.load(Ordering::SeqCst) != generation {
        return Err(PluginRuntimeError::Cancelled);
    }
    // arm 取消代际（基线 = 发出时的代际 + 1）；离开本函数即解除。
    let gen_base = generation + 1;
    invoke_base.store(gen_base, Ordering::SeqCst);
    struct DisarmBase<'a>(&'a AtomicU64);
    impl Drop for DisarmBase<'_> {
        fn drop(&mut self) {
            self.0.store(0, Ordering::SeqCst);
        }
    }
    let _disarm_base = DisarmBase(invoke_base);
    let gen_cancelled = |base: u64| invoke_cancel.load(Ordering::SeqCst) + 1 != base;
    // 期限 armed：中断回调到点打断 JS（同步死循环也可被打断）；离开本函数即解除。
    invoke_deadline.store(deadline_ms, Ordering::SeqCst);
    struct Disarm<'a>(&'a AtomicU64);
    impl Drop for Disarm<'_> {
        fn drop(&mut self) {
            self.0.store(0, Ordering::SeqCst);
        }
    }
    let _disarm = Disarm(invoke_deadline);
    let timed_out = |deadline_ms: u64| deadline_ms != 0 && epoch_ms_now() >= deadline_ms;
    let f = invoke
        .clone()
        .restore(ctx)
        .map_err(|e| PluginRuntimeError::Plugin(format!("恢复 invoke 失败：{e}")))?;
    let params_value: Value = ctx
        .json_parse(params.to_string())
        .map_err(|e| PluginRuntimeError::Plugin(format!("params 无法转成 JS 值：{e}")))?;
    let value = f
        .call::<_, Value>((method.to_string(), params_value))
        .map_err(|e| {
            if cancel.load(Ordering::SeqCst) || gen_cancelled(gen_base) {
                PluginRuntimeError::Cancelled
            } else if timed_out(deadline_ms) {
                // 被期限打断（同步 `invoke` 超时）。
                PluginRuntimeError::Timeout
            } else {
                PluginRuntimeError::Plugin(describe_error(ctx, e))
            }
        })?;
    let deadline = if deadline_ms == 0 {
        None
    } else {
        Some(Instant::now() + Duration::from_millis(deadline_ms.saturating_sub(epoch_ms_now())))
    };
    let final_value: Value = if let Some(promise) = value.as_promise().cloned() {
        match settle_promise(
            ctx,
            promise,
            pending,
            rx,
            cancel,
            backlog,
            deadline,
            Some((invoke_cancel, gen_base)),
            invoke_deadline,
        ) {
            Ok(v) => v,
            Err(e) => {
                if cancel.load(Ordering::SeqCst) || gen_cancelled(gen_base) {
                    abort_pending(ctx, pending, invoke_deadline);
                    return Err(PluginRuntimeError::Cancelled);
                }
                if timed_out(deadline_ms) {
                    return Err(PluginRuntimeError::Timeout);
                }
                return Err(PluginRuntimeError::Plugin(e));
            }
        }
    } else {
        value
    };
    let json = ctx
        .json_stringify(final_value)
        .map_err(|e| PluginRuntimeError::Plugin(describe_error(ctx, e)))?;
    match json {
        Some(text) => {
            let text = text
                .to_string()
                .map_err(|e| PluginRuntimeError::Plugin(format!("返回值不是合法 UTF-8：{e}")))?;
            serde_json::from_str(&text)
                .map_err(|e| PluginRuntimeError::Plugin(format!("返回值不是合法 JSON：{e}")))
        }
        None => Ok(serde_json::Value::Null),
    }
}

/// M6-8G：`iris.on(eventName, handler)` 的 native 半边。
///
/// `eventName` 必须是 manifest 已声明的订阅（`spec.contributions.events`），否则抛错；
/// 同一事件可注册多个 handler（按注册顺序投递）。回调只入表，不执行。
fn make_subscribe<'js>(
    ctx: &Ctx<'js>,
    declared_events: Vec<String>,
    handlers: HandlerMap,
) -> rquickjs::Result<Function<'js>> {
    Function::new(
        ctx.clone(),
        move |ctx: Ctx<'js>, name: String, handler: Function<'js>| -> rquickjs::Result<()> {
            if !declared_events.iter().any(|e| e == &name) {
                return Err(Exception::throw_message(
                    &ctx,
                    &format!("iris.on: 事件 `{name}` 未在 manifest.events 声明"),
                ));
            }
            handlers
                .borrow_mut()
                .entry(name)
                .or_default()
                .push(Persistent::save(&ctx, handler));
            Ok(())
        },
    )
}

/// M6-8G：把邮箱里按事件名合并好的「最新 + 合并计数」交给已注册的 `iris.on` 回调。
///
/// 回调**同步执行**，单次期限 1 s（超时经中断回调打断）；抛错 / 超时只计数，不影响
/// 宿主与其他订阅。每次投递都是本轮的最新载荷，`coalesced` = 被并入该条的旧事件数。
fn deliver_events<'js>(
    ctx: &Ctx<'js>,
    handlers: &HandlerMap,
    events: &Arc<Mutex<EventShare>>,
    event_pump: &Arc<AtomicBool>,
    invoke_deadline: &Arc<AtomicU64>,
) {
    // 先清 pump 标记再排空邮箱：投递期间新入队的事件会再发一条 EventPump。
    event_pump.store(false, Ordering::SeqCst);
    let batch: Vec<(String, EventEntry)> = {
        let mut share = events.lock().unwrap_or_else(|p| p.into_inner());
        share.mailbox.drain().collect()
    };
    let mut delivered = 0u64;
    let mut errors = 0u64;
    let mut timeouts = 0u64;
    for (name, entry) in batch {
        let registered: Vec<Persistent<Function<'static>>> =
            handlers.borrow().get(&name).cloned().unwrap_or_default();
        for handler in registered {
            let Ok(f) = handler.restore(ctx) else {
                continue;
            };
            let arg = (|| -> rquickjs::Result<Value<'js>> {
                let obj = Object::new(ctx.clone())?;
                obj.set("name", name.clone())?;
                let payload: Value<'js> = ctx.json_parse(entry.payload.to_string())?;
                obj.set("payload", payload)?;
                obj.set("coalesced", entry.coalesced)?;
                Ok(obj.into_value())
            })();
            let Ok(arg) = arg else {
                errors = errors.saturating_add(1);
                continue;
            };
            // 单次 1 s 期限：到点由中断回调打断同步死循环（与 invoke 期限同一条路）。
            // 记下旧值并在回调返回后恢复：不能把外层 invoke 的期限清成 0。
            let deadline = epoch_ms_now() + EVENT_HANDLER_DEADLINE_MS;
            let outer = invoke_deadline.swap(deadline, Ordering::SeqCst);
            let result: rquickjs::Result<Value<'js>> = f.call((arg,));
            invoke_deadline.store(outer, Ordering::SeqCst);
            match result {
                Ok(_) => delivered = delivered.saturating_add(1),
                Err(e) => {
                    let over = epoch_ms_now() >= deadline;
                    // 清掉挂起的 JS 异常（describe_error 内部会 catch）。
                    let _ = describe_error(ctx, e);
                    if over {
                        timeouts = timeouts.saturating_add(1);
                    } else {
                        errors = errors.saturating_add(1);
                    }
                }
            }
        }
    }
    // 回调里登记的 Promise / job 一并推进（不等待——回调是同步语义）；`await` 续体
    // 同样有时限，到期被中断也计入 handler_timeouts（否则 async 回调能让插件线程卡死）。
    if drain_jobs_within(ctx, invoke_deadline) {
        timeouts = timeouts.saturating_add(1);
    }
    let mut share = events.lock().unwrap_or_else(|p| p.into_inner());
    share.stats.delivered = share.stats.delivered.saturating_add(delivered);
    share.stats.handler_errors = share.stats.handler_errors.saturating_add(errors);
    share.stats.handler_timeouts = share.stats.handler_timeouts.saturating_add(timeouts);
}

#[allow(clippy::too_many_arguments)]
fn install_globals<'js>(
    ctx: &Ctx<'js>,
    spec: &PluginSpec,
    pending: &PendingMap,
    to_plugin: &Sender<ToPlugin>,
    api: &Arc<dyn HostApi>,
    cancel: &Arc<AtomicBool>,
    call_timeout: Duration,
    invoke_deadline: &Arc<AtomicU64>,
    handlers: &HandlerMap,
) -> rquickjs::Result<()> {
    let globals = ctx.globals();
    let iris = Object::new(ctx.clone())?;
    iris.set("pluginId", spec.plugin_id.clone())?;
    let host_call = make_host_call(
        ctx.clone(),
        pending.clone(),
        to_plugin.clone(),
        spec.plugin_id.clone(),
        api.clone(),
        cancel.clone(),
        call_timeout,
        invoke_deadline.clone(),
    )?;
    globals.set("__irisHostCall", host_call)?;
    // M6-8G：`iris.on(eventName, handler)` 的 native 半边（只接受 manifest 已声明的订阅）。
    let subscribe = make_subscribe(ctx, spec.contributions.events.clone(), handlers.clone())?;
    globals.set("__irisOn", subscribe)?;
    globals.set("iris", iris)?;
    // `iris.call(method, params)` 是 JS 包装：把 params 序列化成 JSON 再进 native
    // （native 只处理字符串，避免跨语言对象绑定）。
    ctx.eval::<(), _>(
        r#"
        (() => {
          const native = globalThis.__irisHostCall;
          delete globalThis.__irisHostCall;
          Object.defineProperty(globalThis.iris, "call", {
            value: function call(method, params) {
              let json;
              try {
                json = JSON.stringify(params === undefined ? null : params);
              } catch (e) {
                return Promise.reject(e);
              }
              if (json === undefined) json = "null";
              return native(String(method), json);
            },
            writable: false,
            enumerable: true,
            configurable: false,
          });
          const nativeOn = globalThis.__irisOn;
          delete globalThis.__irisOn;
          Object.defineProperty(globalThis.iris, "on", {
            value: function on(eventName, handler) {
              if (typeof handler !== "function") {
                throw new TypeError("iris.on: handler 必须是函数");
              }
              nativeOn(String(eventName), handler);
            },
            writable: false,
            enumerable: true,
            configurable: false,
          });
          Object.freeze(globalThis.iris);
        })();
        "#,
    )?;
    Ok(())
}

static CALL_ID: AtomicU64 = AtomicU64::new(1);

/// 每个插件实例的在途 `iris.call` 上限（M6-8D 复核补齐）。
///
/// 每次宿主调用占一个宿主线程；没有上限时，一个不 `await` 的循环就能无限起线程。
/// 超出时立即以 `UNAVAILABLE` 拒绝（不排队、不起线程）。
pub const MAX_IN_FLIGHT_HOST_CALLS: usize = 16;

/// 有时限地推进微任务队列（M6-8G 复核）。
///
/// `ctx.drain_jobs()` 跑的 `await` 续体与 `.then` 回调和同步代码一样在 QuickJS 里执行，
/// 但中断回调只看 `invoke_deadline`——旧代码在事件投递尾 / 事件循环顶把它清成 0，于是
/// `async () => { await 0; while (true) {} }` 这样的回调会让插件线程永久卡住，之后任何
/// invoke 都不再返回。因此推进队列前先保证有期限：已有 invoke 期限（含宿主调用顺延）沿用，
/// 否则临时 arm 1 s，drain 完恢复原值。
///
/// 返回 `true` 表示 drain 因到期被打断（事件投递据此计入 `handler_timeouts`）；
/// 普通异常不算。
fn drain_jobs_within(ctx: &Ctx<'_>, invoke_deadline: &AtomicU64) -> bool {
    struct Restore<'a>(&'a AtomicU64, u64);
    impl Drop for Restore<'_> {
        fn drop(&mut self) {
            self.0.store(self.1, Ordering::SeqCst);
        }
    }
    let prev = invoke_deadline.load(Ordering::SeqCst);
    let limit = if prev == 0 {
        let temp = epoch_ms_now() + MICROTASK_DRAIN_DEADLINE_MS;
        invoke_deadline.store(temp, Ordering::SeqCst);
        temp
    } else {
        prev
    };
    let _restore = Restore(invoke_deadline, prev);
    let outcome = ctx.drain_jobs();
    outcome.is_err() && epoch_ms_now() >= limit
}

/// 把 armed 的 invoke 截止时刻抬高到不早于 `until_ms`（未 armed 时不动）。
fn bump_invoke_deadline(invoke_deadline: &AtomicU64, until_ms: u64) {
    let mut current = invoke_deadline.load(Ordering::SeqCst);
    while current != 0 && current < until_ms {
        match invoke_deadline.compare_exchange(
            current,
            until_ms,
            Ordering::SeqCst,
            Ordering::SeqCst,
        ) {
            Ok(_) => break,
            Err(actual) => current = actual,
        }
    }
}

/// 停用时拒绝全部未完成宿主调用的固定错误。
fn call_cancelled() -> HostCallError {
    HostCallError::new("CANCELLED", "插件已停用，调用被取消")
}

#[allow(clippy::too_many_arguments)]
fn make_host_call<'js>(
    ctx: Ctx<'js>,
    pending: PendingMap,
    to_plugin: Sender<ToPlugin>,
    plugin_id: String,
    api: Arc<dyn HostApi>,
    cancel: Arc<AtomicBool>,
    call_timeout: Duration,
    invoke_deadline: Arc<AtomicU64>,
) -> rquickjs::Result<Function<'js>> {
    Function::new(
        ctx,
        move |ctx: Ctx<'js>, method: String, params_json: String| -> rquickjs::Result<Value<'js>> {
            let (promise, resolve, reject) = ctx.promise()?;
            if pending.borrow().len() >= MAX_IN_FLIGHT_HOST_CALLS {
                let busy = || {
                    HostCallError::new(
                        "UNAVAILABLE",
                        format!(
                            "在途宿主调用已达上限（{MAX_IN_FLIGHT_HOST_CALLS}）：先 await 已发出的调用"
                        ),
                    )
                };
                let call = PendingCall {
                    resolve: Persistent::save(&ctx, resolve),
                    reject: Persistent::save(&ctx, reject),
                    deadline: Instant::now(),
                };
                reject_pending(&ctx, call, &busy(), &invoke_deadline);
                return Ok(promise.into_value());
            }
            let call_id = CALL_ID.fetch_add(1, Ordering::SeqCst);
            // M6-8D：长任务用宿主给的执行预算（`timeout_for`），其余用默认 call_timeout。
            let timeout = api.timeout_for(&method).unwrap_or(call_timeout);
            // 在途宿主调用的期限晚于 invoke 期限时，中断回调也顺延到宿主调用期限：
            // 否则 `await` 长任务的插件会被 invoke 的默认期限提前打断。
            bump_invoke_deadline(
                &invoke_deadline,
                epoch_ms_now() + timeout.as_millis() as u64,
            );
            pending.borrow_mut().insert(
                call_id,
                PendingCall {
                    resolve: Persistent::save(&ctx, resolve),
                    reject: Persistent::save(&ctx, reject),
                    deadline: Instant::now() + timeout,
                },
            );
            let params: serde_json::Value =
                serde_json::from_str(&params_json).unwrap_or(serde_json::Value::Null);
            let request = HostRequest {
                plugin_id: plugin_id.clone(),
                method,
                params,
            };
            let api = api.clone();
            let tx = to_plugin.clone();
            let cancelled = cancel.clone();
            let spawned = std::thread::Builder::new()
                .name("iris-host-api".to_string())
                .spawn(move || {
                    let result = if cancelled.load(Ordering::SeqCst) {
                        Err(call_cancelled())
                    } else {
                        api.call(request)
                    };
                    let _ = tx.send(ToPlugin::HostResult { call_id, result });
                });
            if let Err(e) = spawned {
                pending.borrow_mut().remove(&call_id);
                return Err(rquickjs::Error::new_from_js_message(
                    "host call",
                    "Promise",
                    format!("无法启动宿主调用线程：{e}"),
                ));
            }
            Ok(promise.into_value())
        },
    )
}
