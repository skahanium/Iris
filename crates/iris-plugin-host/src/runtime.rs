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
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rquickjs::{Context, Ctx, Function, Module, Object, Persistent, Promise, Runtime, Value};

use crate::bridge::{HostApi, HostCallError, HostRequest};
use crate::loader::{PluginLoader, PluginResolver};

/// `iris.call` 的默认超时。
pub const DEFAULT_CALL_TIMEOUT: Duration = Duration::from_secs(10);

/// 激活（入口模块求值 + `activate()`）的默认超时。
pub const DEFAULT_ACTIVATE_TIMEOUT: Duration = Duration::from_secs(10);

/// 一次激活的静态描述（来自已准入的 manifest 与宿主路径）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ContributionSet {
    pub commands: Vec<String>,
    pub renderers: Vec<String>,
    pub slots: Vec<String>,
    pub events: Vec<String>,
}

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
    /// 宿主调用插件导出的 `invoke(method, params)`。
    Invoke {
        method: String,
        params: serde_json::Value,
        /// 绝对截止时刻（epoch ms；0 = 不设期限）。
        deadline_ms: u64,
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
    join: Option<JoinHandle<()>>,
    contributions: ContributionSet,
    starting: bool,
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

        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.active.contains_key(&spec.plugin_id) {
            return Err(PluginRuntimeError::AlreadyActive(spec.plugin_id.clone()));
        }

        let plugin_id = spec.plugin_id.clone();
        let (tx, rx) = mpsc::channel::<ToPlugin>();
        let cancel = Arc::new(AtomicBool::new(false));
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
        let thread_tx = tx.clone();
        let call_timeout = self.call_timeout;

        let join = std::thread::Builder::new()
            .name(format!("iris-plugin-{}", spec.plugin_id))
            .spawn(move || {
                runtime_thread(
                    thread_spec,
                    api,
                    thread_cancel,
                    rx,
                    thread_tx,
                    ready_tx,
                    call_timeout,
                );
            })
            .map_err(|e| PluginRuntimeError::Activation(format!("无法启动插件线程：{e}")))?;

        inner.active.insert(
            spec.plugin_id.clone(),
            Instance {
                tx,
                cancel,
                join: Some(join),
                contributions,
                starting: true,
            },
        );
        drop(inner);

        let ready = match ready_rx.recv_timeout(self.activate_timeout) {
            Ok(r) => r,
            Err(RecvTimeoutError::Timeout) => Err("__TIMEOUT__".to_string()),
            Err(RecvTimeoutError::Disconnected) => Err("插件线程提前退出".to_string()),
        };

        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match ready {
            Ok(()) => {
                if let Some(inst) = inner.active.get_mut(&spec.plugin_id) {
                    inst.starting = false;
                }
                Ok(())
            }
            Err(msg) => {
                if let Some(mut inst) = inner.active.remove(&spec.plugin_id) {
                    inst.cancel.store(true, Ordering::SeqCst);
                    let _ = inst.tx.send(ToPlugin::Stop);
                    if let Some(join) = inst.join.take() {
                        let _ = join.join();
                    }
                }
                drop(inner);
                if msg == "__TIMEOUT__" {
                    Err(PluginRuntimeError::Timeout)
                } else {
                    Err(PluginRuntimeError::Activation(msg))
                }
            }
        }
    }

    /// 停用：置取消、发 Stop、等线程结束并回收（撤回贡献 = 从活动表移除）。
    pub fn deactivate(&self, plugin_id: &str) -> Result<(), PluginRuntimeError> {
        let inst = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            inner.active.remove(plugin_id)
        };
        let Some(mut inst) = inst else {
            return Err(PluginRuntimeError::NotActive(plugin_id.to_string()));
        };
        inst.cancel.store(true, Ordering::SeqCst);
        let _ = inst.tx.send(ToPlugin::Stop);
        if let Some(join) = inst.join.take() {
            let _ = join.join();
        }
        Ok(())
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

    /// 停止某插件并返回其贡献快照（测试 / 08D 取用）。
    pub fn contributions_of(&self, plugin_id: &str) -> Option<ContributionSet> {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner
            .active
            .get(plugin_id)
            .filter(|i| !i.starting)
            .map(|i| i.contributions.clone())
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
        let tx = {
            let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            inner
                .active
                .get(plugin_id)
                .filter(|i| !i.starting)
                .map(|i| i.tx.clone())
                .ok_or_else(|| PluginRuntimeError::NotActive(plugin_id.to_string()))?
        };
        let (reply_tx, reply_rx) =
            mpsc::sync_channel::<Result<serde_json::Value, PluginRuntimeError>>(1);
        let deadline_ms = epoch_ms_now() + timeout.as_millis() as u64;
        let _ = tx.send(ToPlugin::Invoke {
            method: method.to_string(),
            params,
            deadline_ms,
            reply: reply_tx,
        });
        match reply_rx.recv_timeout(timeout + Duration::from_millis(50)) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => Err(PluginRuntimeError::Timeout),
            Err(RecvTimeoutError::Disconnected) => Err(PluginRuntimeError::Cancelled),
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
fn runtime_thread(
    spec: PluginSpec,
    api: Arc<dyn HostApi>,
    cancel: Arc<AtomicBool>,
    rx: Receiver<ToPlugin>,
    to_plugin: Sender<ToPlugin>,
    ready_tx: SyncSender<Result<(), String>>,
    call_timeout: Duration,
) {
    let mut ready_sent = false;
    let outcome = run_runtime(
        &spec,
        &api,
        &cancel,
        &rx,
        &to_plugin,
        call_timeout,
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

fn run_runtime(
    spec: &PluginSpec,
    api: &Arc<dyn HostApi>,
    cancel: &Arc<AtomicBool>,
    rx: &Receiver<ToPlugin>,
    to_plugin: &Sender<ToPlugin>,
    call_timeout: Duration,
    ready: &mut dyn FnMut(Result<(), String>),
) -> Result<(), String> {
    let rt = Runtime::new().map_err(|e| format!("Runtime::new 失败：{e}"))?;
    let cancel_for_interrupt = cancel.clone();
    // 停用钩子（deactivate()）有一段限时宽限：宽限期内不打断它，超时则照常打断。
    let grace_until = Arc::new(AtomicU64::new(0));
    let grace_for_interrupt = grace_until.clone();
    rt.set_interrupt_handler(Some(Box::new(move || {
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

    let engine = ctx.with(|ctx| -> Result<(), String> {
        install_globals(&ctx, spec, &pending, to_plugin, api, cancel, call_timeout)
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
                settle_promise(&ctx, promise, &pending, rx, cancel, &mut backlog, None)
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
        );

        // 退出前：取消所有未完成的宿主调用（插件看到的拒绝原因是 CANCELLED），并清理持久引用。
        {
            let expired: Vec<PendingCall> = pending.borrow_mut().drain().map(|(_, v)| v).collect();
            for call in expired {
                reject_pending(&ctx, call, "CANCELLED", "插件已停用，调用被取消");
            }
            let _ = ctx.drain_jobs();
        }
        // 停用导出：显式生命周期钩子，尽力而为（异常 / 未落定的 promise 不阻塞回收）。
        if let Some(deactivate_export) = deactivate_export
            && let Ok(f) = deactivate_export.restore(&ctx)
        {
            // 限时宽限（500ms）：允许钩子做收尾；超时仍由中断回调打断，停用不会无限等。
            grace_until.store(epoch_ms_now() + 500, Ordering::SeqCst);
            let _ = f.call::<_, Value>(());
            let _ = ctx.drain_jobs();
            // 停用钩子自己也可能发起宿主调用：同样取消并清掉，不能在运行时里留 Persistent。
            let extra: Vec<PendingCall> = pending.borrow_mut().drain().map(|(_, v)| v).collect();
            for call in extra {
                reject_pending(&ctx, call, "CANCELLED", "插件已停用，调用被取消");
            }
            let _ = ctx.drain_jobs();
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
fn serve<'js>(
    ctx: &Ctx<'js>,
    invoke: Option<&Persistent<Function<'static>>>,
    pending: &PendingMap,
    rx: &Receiver<ToPlugin>,
    cancel: &Arc<AtomicBool>,
    backlog: &mut Vec<ToPlugin>,
    call_timeout: Duration,
) -> Result<(), String> {
    loop {
        let _ = ctx.drain_jobs();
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
                expire_pending(ctx, pending);
            }
            Some(ToPlugin::Stop) => return Ok(()),
            Some(ToPlugin::HostResult { call_id, result }) => {
                resolve_host_result(ctx, pending, call_id, result);
            }
            Some(ToPlugin::Invoke {
                method,
                params,
                deadline_ms,
                reply,
            }) => {
                let result = handle_invoke(
                    ctx,
                    invoke,
                    &method,
                    params,
                    deadline_ms,
                    pending,
                    rx,
                    cancel,
                    backlog,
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

fn expire_pending<'js>(ctx: &Ctx<'js>, pending: &PendingMap) {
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
            reject_pending(ctx, call, "TIMED_OUT", "宿主 API 调用超时");
        }
    }
    if any {
        let _ = ctx.drain_jobs();
    }
}

fn resolve_host_result<'js>(
    ctx: &Ctx<'js>,
    pending: &PendingMap,
    call_id: u64,
    result: Result<serde_json::Value, HostCallError>,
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
                    reject_pending(ctx, call, "HOST_ERROR", &format!("宿主结果无法解析：{e}"));
                }
            }
        }
        Err(err) => reject_pending(ctx, call, &err.code, &err.message),
    }
    let _ = ctx.drain_jobs();
}

fn reject_pending<'js>(ctx: &Ctx<'js>, call: PendingCall, code: &str, message: &str) {
    let err = match make_error(ctx, code, message) {
        Some(e) => e,
        None => return,
    };
    if let Ok(f) = call.reject.restore(ctx) {
        let _ = f.call::<_, ()>((err,));
    }
    let _ = ctx.drain_jobs();
}

/// 构造带 `code` 的 JS Error 对象。
fn make_error<'js>(ctx: &Ctx<'js>, code: &str, message: &str) -> Option<Value<'js>> {
    let factory: Function = ctx
        .eval::<Function, _>(
            "(code, message) => { const e = new Error(message); e.code = code; return e; }",
        )
        .ok()?;
    factory
        .call::<_, Value>((code.to_string(), message.to_string()))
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
) -> Result<Value<'js>, String> {
    loop {
        if let Some(result) = promise.result::<Value>() {
            return match result {
                Ok(v) => Ok(v),
                Err(e) => Err(describe_error(ctx, e)),
            };
        }
        let _ = ctx.drain_jobs();
        if let Some(result) = promise.result::<Value>() {
            return match result {
                Ok(v) => Ok(v),
                Err(e) => Err(describe_error(ctx, e)),
            };
        }
        if cancel.load(Ordering::SeqCst) {
            return Err("插件已停用".to_string());
        }
        if deadline.is_some_and(|d| Instant::now() >= d) {
            return Err("超时".to_string());
        }
        let wait = next_wait(pending, Duration::from_millis(50));
        match rx.recv_timeout(wait) {
            Ok(ToPlugin::HostResult { call_id, result }) => {
                resolve_host_result(ctx, pending, call_id, result);
            }
            Ok(ToPlugin::Stop) => return Err("插件已停用".to_string()),
            Ok(other) => backlog.push(other),
            Err(RecvTimeoutError::Timeout) => expire_pending(ctx, pending),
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
    pending: &PendingMap,
    rx: &Receiver<ToPlugin>,
    cancel: &Arc<AtomicBool>,
    backlog: &mut Vec<ToPlugin>,
) -> Result<serde_json::Value, PluginRuntimeError> {
    let Some(invoke) = invoke else {
        return Err(PluginRuntimeError::InvokeUnavailable(method.to_string()));
    };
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
            if cancel.load(Ordering::SeqCst) {
                PluginRuntimeError::Cancelled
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
        match settle_promise(ctx, promise, pending, rx, cancel, backlog, deadline) {
            Ok(v) => v,
            Err(e) => {
                if cancel.load(Ordering::SeqCst) {
                    return Err(PluginRuntimeError::Cancelled);
                }
                if deadline_ms != 0 && epoch_ms_now() >= deadline_ms {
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

fn install_globals<'js>(
    ctx: &Ctx<'js>,
    spec: &PluginSpec,
    pending: &PendingMap,
    to_plugin: &Sender<ToPlugin>,
    api: &Arc<dyn HostApi>,
    cancel: &Arc<AtomicBool>,
    call_timeout: Duration,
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
    )?;
    globals.set("__irisHostCall", host_call)?;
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
          Object.freeze(globalThis.iris);
        })();
        "#,
    )?;
    Ok(())
}

static CALL_ID: AtomicU64 = AtomicU64::new(1);

fn make_host_call<'js>(
    ctx: Ctx<'js>,
    pending: PendingMap,
    to_plugin: Sender<ToPlugin>,
    plugin_id: String,
    api: Arc<dyn HostApi>,
    cancel: Arc<AtomicBool>,
    call_timeout: Duration,
) -> rquickjs::Result<Function<'js>> {
    Function::new(
        ctx,
        move |ctx: Ctx<'js>, method: String, params_json: String| -> rquickjs::Result<Value<'js>> {
            let (promise, resolve, reject) = ctx.promise()?;
            let call_id = CALL_ID.fetch_add(1, Ordering::SeqCst);
            // M6-8D：长任务用宿主给的执行预算（`timeout_for`），其余用默认 call_timeout。
            let timeout = api.timeout_for(&method).unwrap_or(call_timeout);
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
                        Err(HostCallError::new("CANCELLED", "插件已停用"))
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
