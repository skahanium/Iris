//! IPC 契约：类型与 Tauri 命令的唯一来源（m0 共用约定）。
//!
//! `CommandDescriptor` 在 iris-core 定义，此处只 re-export。
//! 唯一写入口 `command_execute`；会话由 `AppState` 持有，不再使用进程全局 vault。

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use iris_core::commands;
use iris_core::error::CoreError;
use iris_core::index::IndexStatus;
use iris_core::run::{CancelDisposition, CancelToken};
use iris_core::session::Session;
use iris_core::vault::DocContent;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

/// 外壳持有的会话状态（每个应用实例一份）。
#[derive(Clone)]
pub struct AppState {
    session: Arc<Mutex<Session>>,
    /// 仅测试钩子使用：进程启动时刻，用于冷启动计时。
    started: std::time::Instant,
    runs: RunRegistry,
    /// 安全模式（M6-8H 起可在会话内进入）：进程以 `--safe-mode` / `IRIS_SAFE_MODE=1` 启动、
    /// 「下次以安全模式启动」标记被消费、或本次会话执行了「立即卸载全部」时置真；
    /// 置真后本次会话不再激活任何插件（契约 §8：不加载、不执行、不贡献）。
    safe_mode: Arc<std::sync::atomic::AtomicBool>,
    /// 插件运行时宿主（M6-8C 运行时；M6-8D 的 `KernelHostApi` 作为宿主 API 执行端）。
    /// 激活入口：开库与 `app.pluginSetEnabled` 成功后接线（见 `activate_admitted_plugins`）。
    plugin_host: Arc<iris_plugin_host::PluginHost>,
    /// 插件宿主的内核执行端（与 `plugin_host` 共用同一个实例）。
    host_api: Arc<KernelHostApi>,
    /// M6-8G：每插件并发渲染闸（上限 2；超出即 `RENDER_BUSY`，不排队）。
    render_gate: Arc<RenderGate>,
}

impl Default for AppState {
    fn default() -> Self {
        let session = Arc::new(Mutex::new(Session::new()));
        let runs = RunRegistry::default();
        let host_api = Arc::new(KernelHostApi::with_runs(session.clone(), runs.clone()));
        let plugin_host = Arc::new(iris_plugin_host::PluginHost::new(host_api.clone()));
        Self {
            session,
            started: std::time::Instant::now(),
            runs,
            safe_mode: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            plugin_host,
            host_api,
            render_gate: Arc::new(RenderGate::default()),
        }
    }
}

impl AppState {
    /// 测试注入：替换网络网关（不触真网络）。
    #[cfg(test)]
    pub fn with_net(net: Arc<iris_plugin_host::NetGateway>) -> Self {
        Self::with_gateways(net, Arc::new(crate::secrets::Secrets::os()))
    }

    /// 测试注入：替换网络网关与 secure-storage 网关（不触真网络 / 真 keychain）。
    #[cfg(test)]
    pub fn with_gateways(
        net: Arc<iris_plugin_host::NetGateway>,
        secrets: Arc<crate::secrets::Secrets>,
    ) -> Self {
        let session = Arc::new(Mutex::new(Session::new()));
        let runs = RunRegistry::default();
        let host_api = Arc::new(KernelHostApi::with_gateways(session.clone(), net, secrets));
        let plugin_host = Arc::new(iris_plugin_host::PluginHost::new(host_api.clone()));
        Self {
            session,
            started: std::time::Instant::now(),
            runs,
            safe_mode: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            plugin_host,
            host_api,
            render_gate: Arc::new(RenderGate::default()),
        }
    }

    pub fn new() -> Self {
        let safe_mode = std::env::var("IRIS_SAFE_MODE").is_ok_and(|v| v == "1")
            || std::env::args().any(|a| a == "--safe-mode");
        Self {
            safe_mode: Arc::new(std::sync::atomic::AtomicBool::new(safe_mode)),
            ..Self::default()
        }
    }

    /// 本次会话是否处于安全模式（不加载、不执行、不贡献）。
    pub fn is_safe_mode(&self) -> bool {
        self.safe_mode.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// 进入安全模式（「立即卸载全部」用）：只影响本次会话，**不改写**启用状态。
    pub fn enter_safe_mode(&self) {
        self.safe_mode
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }

    /// 插件运行时宿主（M6-8C）。
    pub fn plugin_host(&self) -> &Arc<iris_plugin_host::PluginHost> {
        &self.plugin_host
    }

    /// `iris.call` 的内核执行端（M6-8D）：在途长任务按插件登记，可按插件取消。
    pub fn host_api(&self) -> &Arc<KernelHostApi> {
        &self.host_api
    }

    /// M6-8G：尝试占一个渲染名额（每插件 ≤2）。占不到 → `None`（调用方回 `RENDER_BUSY`）。
    fn try_begin_render(&self, plugin_id: &str) -> Option<RenderPermit> {
        self.render_gate.try_acquire(plugin_id)
    }
}

/// M6-8G：每插件并发渲染闸（`plugins.md` §6：每插件并发 ≤2，超出 `RENDER_BUSY`）。
///
/// 只把**正在插件线程里执行的**渲染调用计数；名额随 RAII 守卫释放（含 `spawn_blocking`
/// 任务 panic / 被丢弃的路径）。不做队列：满了立刻拒绝。
#[derive(Default)]
struct RenderGate {
    counts: Mutex<HashMap<String, usize>>,
}

/// 渲染并发上限（contract 固定值）。
const MAX_CONCURRENT_RENDERS_PER_PLUGIN: usize = 2;

impl RenderGate {
    fn try_acquire(self: &Arc<Self>, plugin_id: &str) -> Option<RenderPermit> {
        let mut counts = self.counts.lock().unwrap_or_else(|e| e.into_inner());
        let n = counts.entry(plugin_id.to_string()).or_insert(0);
        if *n >= MAX_CONCURRENT_RENDERS_PER_PLUGIN {
            return None;
        }
        *n += 1;
        Some(RenderPermit {
            gate: self.clone(),
            plugin_id: plugin_id.to_string(),
        })
    }

    fn release(&self, plugin_id: &str) {
        let mut counts = self.counts.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(n) = counts.get_mut(plugin_id) {
            if *n > 1 {
                *n -= 1;
            } else {
                counts.remove(plugin_id);
            }
        }
    }
}

/// 渲染名额的 RAII 守卫。
struct RenderPermit {
    gate: Arc<RenderGate>,
    plugin_id: String,
}

impl Drop for RenderPermit {
    fn drop(&mut self) {
        self.gate.release(&self.plugin_id);
    }
}

/// M6-8D：`iris.call(method, params)` 的内核执行端。
///
/// 方法名就是命令 ID。插件**只能调用公共命令**：
/// - 非长任务：`execute_for_plugin_id`（准入 → 启用 → 公共 → 可达性 → 能力 → `when` →
///   执行）在 session 锁内完成，插件调用没有 UI 上下文（`context = null`）；
/// - 长任务（`export.*`）：与宿主同一套锁外分派——锁内授权 + 取 parts，锁外执行，
///   带预算超时（到点 `CancelToken::timeout`）与取消令牌。预算到点 / 取消的终态口径
///   与宿主一致（`TIMED_OUT` / `CANCELLED`、提交点前零副作用）。
///
/// 在途长任务按插件登记（契约 §2 / §7：撤权、禁用、停用都要「取消在途运行」）：
/// [`KernelHostApi::cancel_plugin`] 取消该插件全部未提交的在途令牌。
pub struct KernelHostApi {
    session: Arc<Mutex<Session>>,
    /// M6-8F 网络网关（`iris-plugin-host`）：策略与 IO 全在插件宿主 crate 内，宿主只做
    /// 现场准入并传入 `NetContext`（能力与白名单都不可由插件伪造）。
    net: Arc<iris_plugin_host::NetGateway>,
    /// M6-8F secure-storage 网关（宿主侧 OS keychain + 键名索引）。
    secrets: Arc<crate::secrets::Secrets>,
    /// 与 `AppState::runs` 共享的长任务登记表：插件长任务同样可经 `command_cancel(runId)`
    /// 取消（`runId` 由宿主生成，随导出事件发出）。
    runs: RunRegistry,
    /// plugin_id → 在途长任务的取消令牌（按登记号索引；任务结束即移除）。
    inflight: std::sync::Mutex<
        std::collections::HashMap<String, std::collections::HashMap<u64, CancelToken>>,
    >,
    /// 在途登记号。
    next_run: std::sync::atomic::AtomicU64,
}

impl KernelHostApi {
    #[cfg(test)]
    pub fn new(session: Arc<Mutex<Session>>) -> Self {
        Self::with_runs(session, RunRegistry::default())
    }

    /// 测试注入：替换网络网关的传输 / 解析器（不触真网络）。
    #[cfg(test)]
    pub fn with_net(session: Arc<Mutex<Session>>, net: Arc<iris_plugin_host::NetGateway>) -> Self {
        Self {
            net,
            ..Self::with_runs(session, RunRegistry::default())
        }
    }

    /// 测试注入：替换网络网关与 secure-storage 网关（不触真网络 / 真 keychain）。
    #[cfg(test)]
    pub fn with_gateways(
        session: Arc<Mutex<Session>>,
        net: Arc<iris_plugin_host::NetGateway>,
        secrets: Arc<crate::secrets::Secrets>,
    ) -> Self {
        Self {
            net,
            secrets,
            ..Self::with_runs(session, RunRegistry::default())
        }
    }

    fn with_runs(session: Arc<Mutex<Session>>, runs: RunRegistry) -> Self {
        Self {
            session,
            net: Arc::new(iris_plugin_host::NetGateway::new()),
            secrets: Arc::new(crate::secrets::Secrets::os()),
            runs,
            inflight: std::sync::Mutex::new(std::collections::HashMap::new()),
            next_run: std::sync::atomic::AtomicU64::new(1),
        }
    }

    /// 登记一个在途令牌；返回的守卫在 drop 时注销登记。
    fn track(&self, plugin_id: &str, token: &CancelToken) -> InflightGuard<'_> {
        let run = self
            .next_run
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.inflight
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(plugin_id.to_string())
            .or_default()
            .insert(run, token.clone());
        InflightGuard {
            inflight: &self.inflight,
            plugin_id: plugin_id.to_string(),
            run,
        }
    }

    /// 该插件当前在途（已登记未注销）的长任务数（测试用）。
    #[cfg(test)]
    fn inflight_count(&self, plugin_id: &str) -> usize {
        self.inflight
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(plugin_id)
            .map_or(0, std::collections::HashMap::len)
    }

    /// 取消该插件全部在途长任务与在途网络调用（下一个检查点以 `CANCELLED` 结束；提交点前
    /// 零副作用）。撤权 / 禁用 / 停用三条路径都走这里，M6-8F 起网络调用一并取消。
    pub fn cancel_plugin(&self, plugin_id: &str) {
        if let Some(tokens) = self
            .inflight
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(plugin_id)
        {
            for (_, token) in tokens {
                let _ = token.cancel();
            }
        }
        self.net.cancel_plugin(plugin_id);
    }

    /// 「立即卸载全部」的密钥清理入口（M6-8H）：只删**该 vault** 自己的条目，
    /// 绝不触及他人；返回删除的键数。
    pub fn purge_vault_secrets(
        &self,
        vault_id: &str,
    ) -> Result<usize, crate::secrets::SecretError> {
        self.secrets.purge_vault(vault_id)
    }

    /// M6-8F：`net.*` 的现场准入 + 网关调用。锁内只取 vault 根；准入与网络 IO 在锁外。
    fn call_net(
        &self,
        request: &iris_plugin_host::HostRequest,
    ) -> Result<Value, iris_plugin_host::HostCallError> {
        let id = request.method.as_str();
        let root = {
            let session = iris_core::coord::lock_session(&self.session).map_err(host_error)?;
            match session.vault() {
                Ok(vault) => vault.root_string(),
                // 未开库：与文件网关同口径，按 plugin_disabled 拒绝。
                Err(_) => {
                    return Err(iris_plugin_host::HostCallError::denied(
                        "plugin_disabled",
                        format!("未打开 vault：{id}"),
                        Some(serde_json::json!({ "command": id })),
                    ));
                }
            }
        };
        let access = iris_core::plugin::admit_with_capability(
            std::path::Path::new(&root),
            &request.plugin_id,
            iris_core::plugin::grants::app_data_dir(),
            id,
            iris_core::model::Capability::Network,
        )
        .map_err(host_error)?;
        let ctx = iris_plugin_host::NetContext {
            plugin_id: access.plugin_id().to_string(),
            allowed_hosts: access.network_allow().to_vec(),
            deadline: iris_plugin_host::net::timeout_for(id)
                .unwrap_or(iris_plugin_host::DEFAULT_CALL_TIMEOUT),
        };
        self.net.call(&ctx, id, &request.params)
    }

    /// M6-8F：`secrets.*` 的现场准入 + 网关调用。锁内只取 vault 根；准入、vault 身份与
    /// keychain IO 在锁外。密钥与 vault 写无关，**不**过只读闸门。
    fn call_secrets(
        &self,
        request: &iris_plugin_host::HostRequest,
    ) -> Result<Value, iris_plugin_host::HostCallError> {
        let id = request.method.as_str();
        let root = {
            let session = iris_core::coord::lock_session(&self.session).map_err(host_error)?;
            match session.vault() {
                Ok(vault) => vault.root_string(),
                Err(_) => {
                    return Err(iris_plugin_host::HostCallError::denied(
                        "plugin_disabled",
                        format!("未打开 vault：{id}"),
                        Some(serde_json::json!({ "command": id })),
                    ));
                }
            }
        };
        let access = iris_core::plugin::admit_with_capability(
            std::path::Path::new(&root),
            &request.plugin_id,
            iris_core::plugin::grants::app_data_dir(),
            id,
            iris_core::model::Capability::SecureStorage,
        )
        .map_err(host_error)?;
        // vault 身份不可解析即 UNAVAILABLE（与授权 fail-closed 同口径，绝不猜）。
        let vault_id = iris_core::plugin::grants::vault_id(std::path::Path::new(&root))
            .map_err(|e| iris_plugin_host::HostCallError::new("UNAVAILABLE", e.to_string()))?;
        self.secrets
            .call(&vault_id, access.plugin_id(), id, &request.params)
    }

    fn dispatch(&self, request: &iris_plugin_host::HostRequest) -> Result<Value, CoreError> {
        let id = request.method.as_str();
        // M6-8E 文件网关：固定方法面（fs / ext / data / cache）不是公共命令，先于注册表分派；
        // 未知方法仍落到下方的 `INVALID_COMMAND`。
        if iris_core::plugin::gateway::is_method(id) {
            return iris_core::plugin::gateway::call(
                &self.session,
                &request.plugin_id,
                iris_core::plugin::grants::app_data_dir(),
                id,
                &request.params,
            );
        }
        let Some(desc) = commands::registry().iter().find(|d| d.id == id) else {
            return Err(CoreError::InvalidCommand);
        };
        if !desc.long_running {
            let mut session = iris_core::coord::lock_session(&self.session)?;
            return commands::execute_for_plugin_id(
                &mut session,
                &request.plugin_id,
                iris_core::plugin::grants::app_data_dir(),
                id,
                request.params.clone(),
                &Value::Null,
            );
        }

        // —— 长任务：锁外分派（与宿主 export 同一管线）——
        // 每条 long_running 命令都必须有预算：漏配是缺陷，不静默兜底。
        let budget_ms = execution_budget_ms(id)
            .ok_or_else(|| CoreError::Internal(format!("long_running 命令 `{id}` 没有执行预算")))?;
        let token = CancelToken::new();
        let _guard = self.track(&request.plugin_id, &token);
        // 预算超时：与宿主 command_execute 的计时线程同构（到点抢占终态）。
        let timer_token = token.clone();
        let (_done_tx, done_rx) = std::sync::mpsc::channel::<()>();
        std::thread::Builder::new()
            .name("iris-plugin-run-deadline".into())
            .spawn(move || {
                if done_rx
                    .recv_timeout(std::time::Duration::from_millis(budget_ms))
                    .is_err()
                {
                    timer_token.timeout();
                }
            })
            .map_err(|e| CoreError::Internal(format!("无法启动预算计时线程：{e}")))?;
        // 插件长任务与宿主长任务共用同一张 `RunRegistry`：`runId` 随事件发出，
        // `command_cancel(runId)` 可取消；撤权 / 禁用 / 停用仍按插件取消全部在途令牌。
        let run_id = auto_run_id();
        if !self.runs.register(
            &run_id,
            ActiveRun {
                token: token.clone(),
                cancelable: desc.long_running && desc.cancelable,
            },
        ) {
            return Err(CoreError::Internal(format!(
                "插件长任务的 runId `{run_id}` 与在途运行冲突"
            )));
        }
        // 无论成功、报错、取消还是 panic unwind，登记都要在本次分派结束时注销。
        struct RunFinish<'a> {
            runs: &'a RunRegistry,
            run_id: String,
        }
        impl Drop for RunFinish<'_> {
            fn drop(&mut self) {
                self.runs.finish(&self.run_id);
            }
        }
        let _finish = RunFinish {
            runs: &self.runs,
            run_id: run_id.clone(),
        };
        dispatch_plugin_long(
            &self.session,
            &request.plugin_id,
            desc,
            &request.params,
            &token,
            Some(&run_id),
        )
        // `_finish` / `_guard` 在此之后 drop：注销登记并让计时线程随 `done_tx` 一起退出。
    }
}

/// 在途令牌的登记守卫：drop 时把令牌从登记表移除。
struct InflightGuard<'a> {
    inflight: &'a std::sync::Mutex<
        std::collections::HashMap<String, std::collections::HashMap<u64, CancelToken>>,
    >,
    plugin_id: String,
    run: u64,
}

impl Drop for InflightGuard<'_> {
    fn drop(&mut self) {
        let mut inflight = self.inflight.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(tokens) = inflight.get_mut(&self.plugin_id) {
            tokens.remove(&self.run);
            if tokens.is_empty() {
                inflight.remove(&self.plugin_id);
            }
        }
    }
}

/// M6-8D：插件对长任务（`export.*`）的锁外分派。
///
/// 锁内只做「授权（准入 + 启用 + 公共 + 可达性 + 能力）→ `when`（插件调用没有
/// UI 上下文）→ 取 parts」，锁外跑与宿主相同的导出管线。`token` 由调用方持有：
/// `KernelHostApi` 用预算计时线程到点 `timeout()`，撤权 / 禁用 / 停用时 `cancel()`；
/// 取消与超时在检查点生效，提交点前被抢占一律零副作用（与宿主同口径）。
fn dispatch_plugin_long(
    session: &Arc<Mutex<Session>>,
    plugin_id: &str,
    desc: &CommandDescriptor,
    params: &Value,
    token: &CancelToken,
    run_id: Option<&str>,
) -> Result<Value, CoreError> {
    let (root, sink, args) = {
        let session = iris_core::coord::lock_session(session)?;
        commands::authorize_plugin_command(
            &session,
            plugin_id,
            iris_core::plugin::grants::app_data_dir(),
            &desc.id,
        )?;
        if !commands::when_satisfied(
            desc.when,
            session.has_vault(),
            session.has_index(),
            &Value::Null,
        ) {
            return Err(CoreError::Unavailable);
        }
        let (root, sink) = session.export_parts()?;
        let args = commands::export_args(params)?;
        (root, sink, args)
    };
    let format = desc.id.rsplit('.').next().unwrap_or_default();
    let (path, format) = Session::export_doc_with_cancel(
        &root,
        sink,
        &args.doc,
        &args.dest,
        format,
        args.assets,
        args.numbering,
        Some(token),
        run_id,
    )?;
    Ok(serde_json::json!({ "path": path, "format": format }))
}

impl iris_plugin_host::HostApi for KernelHostApi {
    fn call(
        &self,
        request: iris_plugin_host::HostRequest,
    ) -> Result<Value, iris_plugin_host::HostCallError> {
        // M6-8F 网关：固定方法面（`net.*` / `secrets.*`）不是公共命令，先于注册表分派；
        // 准入在锁外完成，网络 IO 由插件宿主 crate 的网关执行，密钥由宿主 keychain 网关执行。
        if iris_plugin_host::net::is_method(&request.method) {
            return self.call_net(&request);
        }
        if crate::secrets::is_method(&request.method) {
            return self.call_secrets(&request);
        }
        self.dispatch(&request).map_err(host_error)
    }
    /// 撤权 / 禁用 / 停用：取消该插件在宿主侧的全部在途长任务与在途网络调用。
    fn cancel_plugin(&self, plugin_id: &str) {
        KernelHostApi::cancel_plugin(self, plugin_id);
    }

    /// 长任务用宿主为该命令维护的执行预算（并留 5s 余量，让命令自己的预算先裁决并
    /// 回 `TIMED_OUT`）；网络网关用网关自己的期限；其余用运行时的默认 `call_timeout`。
    fn timeout_for(&self, method: &str) -> Option<std::time::Duration> {
        if let Some(timeout) = iris_plugin_host::net::timeout_for(method) {
            return Some(timeout);
        }
        execution_budget_ms(method)
            .map(|ms| std::time::Duration::from_millis(budget_with_margin(ms)))
    }
}

/// `CoreError` → `HostCallError`：准入拒绝带结构化原因（契约 §2 词表），插件按 `e.reason`
/// 分支、不解析 message；写前提冲突带 `details.currentHash`（M6-8E）。
fn host_error(e: CoreError) -> iris_plugin_host::HostCallError {
    match e {
        CoreError::PluginAccessDenied {
            reason,
            ref command,
            ref capabilities,
        } => {
            let mut details = serde_json::json!({ "command": command });
            if !capabilities.is_empty() {
                details["capabilities"] = serde_json::json!(capabilities);
            }
            iris_plugin_host::HostCallError::denied(reason.as_str(), e.to_string(), Some(details))
        }
        // 目标消失时 `currentHash` 为 `null`，与 IPC 的 `WRITE_CONFLICT` 同形。
        CoreError::WriteConflict { ref current } => iris_plugin_host::HostCallError {
            code: e.code().to_string(),
            message: e.to_string(),
            reason: None,
            details: Some(serde_json::json!({ "currentHash": current })),
        },
        other => iris_plugin_host::HostCallError {
            code: other.code().to_string(),
            message: other.to_string(),
            reason: None,
            details: None,
        },
    }
}

/// 预算 + 余量：运行时侧的期限略晚于命令自身的预算，让 `TIMED_OUT` 由命令裁决。
fn budget_with_margin(budget_ms: u64) -> u64 {
    budget_ms + 5_000
}

// 命令描述符的唯一定义在 iris-core；re-export 供本模块签名与前端绑定使用。
pub use iris_core::commands::CommandDescriptor;

/// 命令请求信封。`context` 为 `when` 谓词的外壳断言（后端复核）。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct CommandRequest {
    pub id: String,
    #[ts(type = "unknown")]
    pub params: Value,
    #[ts(type = "unknown")]
    pub context: Option<Value>,
    /// M6-7：可取消命令由调用方生成的随机运行标识；不提供则只执行、不能从界面取消。
    #[serde(default, rename = "runId")]
    #[ts(optional)]
    pub run_id: Option<String>,
}

#[derive(Clone)]
struct ActiveRun {
    token: CancelToken,
    cancelable: bool,
}

#[derive(Clone, Default)]
struct RunRegistry {
    active: Arc<Mutex<HashMap<String, ActiveRun>>>,
}

impl RunRegistry {
    fn register(&self, run_id: &str, run: ActiveRun) -> bool {
        let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        if active.contains_key(run_id) {
            return false;
        }
        active.insert(run_id.to_string(), run);
        true
    }

    fn finish(&self, run_id: &str) {
        self.active
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(run_id);
    }

    fn cancel(&self, run_id: &str) -> CommandCancelResult {
        let active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        let Some(run) = active.get(run_id) else {
            return CommandCancelResult {
                accepted: false,
                reason: "not_found".into(),
            };
        };
        if !run.cancelable {
            return CommandCancelResult {
                accepted: false,
                reason: "not_cancelable".into(),
            };
        }
        match run.token.cancel() {
            CancelDisposition::Accepted => CommandCancelResult {
                accepted: true,
                reason: "cancelling".into(),
            },
            CancelDisposition::AlreadyFinishing => CommandCancelResult {
                accepted: false,
                reason: "already_finishing".into(),
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct CommandCancelResult {
    pub accepted: bool,
    pub reason: String,
}

fn execution_budget_ms(id: &str) -> Option<u64> {
    match id {
        "export.docx" | "export.pdf" | "export.typst" => Some(300_000),
        "index.rebuild" | "index.verify" => Some(600_000),
        "app.openVault" => Some(300_000),
        _ => None,
    }
}

fn auto_run_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    format!(
        "run-{}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0),
        SEQ.fetch_add(1, Ordering::Relaxed)
    )
}

/// 命令结果信封：成功恒为 `{ ok: true, value }`。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct CommandResult {
    pub ok: bool,
    #[ts(type = "unknown")]
    pub value: Option<Value>,
}

/// IPC 错误信封 `{ code, message, details? }`。
/// `code` 一律取自 `CoreError::code()`，不在别处手写字符串。
#[derive(Debug, Clone, Deserialize, TS)]
pub struct IpcError {
    pub code: String,
    pub message: String,
    #[ts(type = "unknown", optional)]
    pub details: Option<Value>,
}

// 手写 Serialize 以在保留 `details` 缺省语义的同时避免 ts-rs 对
// `#[serde(skip_serializing_if)]` 的解析警告。
impl Serialize for IpcError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;

        let mut state =
            serializer.serialize_struct("IpcError", 2 + usize::from(self.details.is_some()))?;
        state.serialize_field("code", &self.code)?;
        state.serialize_field("message", &self.message)?;
        if let Some(details) = &self.details {
            state.serialize_field("details", details)?;
        }
        state.end()
    }
}

impl From<CoreError> for IpcError {
    fn from(value: CoreError) -> Self {
        // 错误码一律取自 CoreError::code()；结构化 details 在此唯一映射
        let details = match &value {
            CoreError::WriteConflict { current } => {
                Some(serde_json::json!({ "currentHash": current }))
            }
            CoreError::PartialRewrite { rewritten, failed } => {
                Some(serde_json::json!({ "rewritten": rewritten, "failed": failed }))
            }
            CoreError::PluginAccessDenied {
                reason,
                command,
                capabilities,
            } => {
                let mut details = serde_json::Map::new();
                details.insert("reason".into(), serde_json::json!(reason.as_str()));
                details.insert("command".into(), serde_json::json!(command));
                if !capabilities.is_empty() {
                    details.insert("capabilities".into(), serde_json::json!(capabilities));
                }
                Some(serde_json::Value::Object(details))
            }
            // M6-8G：渲染树校验失败 / 超限的结构化详情（contract 固定字段）。
            CoreError::RenderTreeInvalid { path, reason }
            | CoreError::RenderTooLarge { path, reason } => Some(serde_json::json!({
                "path": path,
                "reason": reason,
            })),
            _ => None,
        };
        IpcError {
            code: value.code().to_string(),
            message: value.to_string(),
            details,
        }
    }
}

/// 同步执行入口：测试与异步包装共用。
///
/// v0.12.11 / B4（ADR-0049）：长任务由 `CommandDescriptor.long_running` 声明，IPC 不再
/// 维护 `LONG_OPS` 名单。锁内只做 `when` 校验 + 取最小 parts（`index.rebuild/verify`
/// 取索引句柄/root/sink，`export.*` 取 root/sink，`app.openVault` 只做 begin），随后
/// 释放 session 锁执行慢工作：
/// - `index.rebuild`：`rebuild_index_with` 按批拿 index 锁，批间释放（见 session.rs）；
/// - `export.*`：Pandoc/Typst 在 session 锁外执行；
/// - `app.openVault`：开库对账在 session 锁外执行，对账期间 `doc_read` 可用。
///
/// 不为长任务引入 `&mut Session` 路径；锁作用域测试见 tests/lock_scope.rs 与本文件 tests。
pub fn execute_request(
    state: &AppState,
    request: CommandRequest,
) -> Result<CommandResult, IpcError> {
    execute_request_with(state, request, None, None)
}

/// M6-7：带取消令牌的同步执行体；宿主异步包装把长任务令牌传到这里。
/// `run_id` 是本次运行的生效标识（调用方提供或宿主生成），长任务发出的
/// `index.*` / `export.*` 事件带它，订阅方据此过滤并发运行。
pub fn execute_request_with(
    state: &AppState,
    request: CommandRequest,
    cancel: Option<&CancelToken>,
    run_id: Option<&str>,
) -> Result<CommandResult, IpcError> {
    let context = request.context.clone().unwrap_or(Value::Null);
    let Some(desc) = commands::registry().iter().find(|d| d.id == request.id) else {
        // M6-8D：不是静态注册表里的宿主命令 → 看是不是活动插件贡献的插件命令。
        if let Some(result) = execute_plugin_command(state, &request) {
            return result;
        }
        return Err(CoreError::InvalidCommand.into());
    };
    if !desc.long_running {
        // 普通命令：写分发仍在 session 锁内（`commands::execute` 需要 `&mut Session`），
        // 旧 watcher 的 join 移到锁外。
        let cancel_inflight = plugin_to_cancel_after(&request);
        // 启停成功后的运行时同步要在锁外做（激活会阻塞到插件就绪或超时）。
        let plugin_enable_sync = if request.id == "app.pluginSetEnabled" {
            request
                .params
                .get("pluginId")
                .and_then(Value::as_str)
                .map(str::to_string)
                .map(|id| {
                    let enabled = request
                        .params
                        .get("enabled")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    (id, enabled)
                })
        } else {
            None
        };
        let (value, retired) = {
            let mut session = iris_core::coord::lock_session(&state.session)?;
            let value = commands::execute(&mut session, &request.id, request.params, &context)?;
            (value, session.take_retired_watchers())
        };
        drop(retired);
        // 契约 §2：撤权 / 禁用在下一次网关调用前生效，并取消该插件未提交的在途运行；
        // M6-8G：同时取消该插件在途的渲染调用（§6「撤权 / 禁用 / 停用取消该插件在途的
        // 渲染调用」）——只打断当前 invoke，不拆运行时（启用状态由本命令自己管）。
        if let Some(plugin_id) = cancel_inflight {
            state.host_api().cancel_plugin(&plugin_id);
            state.plugin_host().cancel_inflight_invokes(&plugin_id);
        }
        if let Some((plugin_id, enabled)) = plugin_enable_sync {
            sync_plugin_runtime_after_set_enabled(state, &plugin_id, enabled);
        }
        return Ok(CommandResult {
            ok: true,
            value: Some(value),
        });
    }

    enum LongAction {
        IndexRebuild(
            iris_core::coord::IndexHandle,
            String,
            iris_core::event::EventSink,
        ),
        IndexVerify(
            iris_core::coord::IndexHandle,
            String,
            iris_core::event::EventSink,
        ),
        Export {
            root: String,
            sink: iris_core::event::EventSink,
            args: commands::ExportArgs,
        },
        OpenVault {
            path: String,
            epoch: u64,
            same_root: bool,
        },
    }

    // 锁内：when 校验 + 取 parts（或 openVault 的 begin）。任何错误也在锁外返回，
    // 旧 watcher handle 在锁外 drop/join。
    let (action_res, retired) = {
        let mut session = iris_core::coord::lock_session(&state.session)?;
        let has_vault = session.has_vault();
        let has_index = session.has_index();
        let res: Result<LongAction, CoreError> =
            if !commands::when_satisfied(desc.when, has_vault, has_index, &context) {
                Err(CoreError::Unavailable)
            } else {
                match request.id.as_str() {
                    "index.rebuild" => {
                        let (index, root, sink) = session.long_op_parts()?;
                        Ok(LongAction::IndexRebuild(index, root, sink))
                    }
                    "index.verify" => {
                        let (index, root, sink) = session.long_op_parts()?;
                        Ok(LongAction::IndexVerify(index, root, sink))
                    }
                    "export.docx" | "export.pdf" | "export.typst" => {
                        let (root, sink) = session.export_parts()?;
                        let args = commands::export_args(&request.params)?;
                        Ok(LongAction::Export { root, sink, args })
                    }
                    "app.openVault" => {
                        let path = request
                            .params
                            .get("path")
                            .and_then(Value::as_str)
                            .ok_or(CoreError::InvalidParams)?
                            .to_string();
                        // M6-7C：锁内只登记开库代数；候选构建与对账全部在锁外，提交点才安装。
                        // 同 root 重开不另起候选监听器（现有监听器已覆盖它）。
                        let epoch = session.begin_open();
                        let same_root = session.is_same_root(&path);
                        Ok(LongAction::OpenVault {
                            path,
                            epoch,
                            same_root,
                        })
                    }
                    other => Err(CoreError::Internal(format!(
                        "long_running 命令未接入锁外分派：{other}"
                    ))),
                }
            };
        (res, session.take_retired_watchers())
    };
    drop(retired);
    let action = action_res.map_err(IpcError::from)?;

    let value = match action {
        LongAction::IndexRebuild(index, root, sink) => {
            let status =
                iris_core::session::rebuild_index_with(&index, &root, sink, cancel, run_id)?;
            serde_json::to_value(&status).map_err(|e| CoreError::Internal(e.to_string()))?
        }
        LongAction::IndexVerify(index, root, sink) => {
            let status =
                iris_core::session::verify_index_with(&index, &root, sink, cancel, run_id)?;
            serde_json::to_value(&status).map_err(|e| CoreError::Internal(e.to_string()))?
        }
        LongAction::Export { root, sink, args } => {
            let format = request.id.rsplit('.').next().unwrap_or_default();
            let (path, format) = iris_core::session::Session::export_doc_with_cancel(
                &root,
                sink,
                &args.doc,
                &args.dest,
                format,
                args.assets,
                args.numbering,
                cancel,
                run_id,
            )?;
            serde_json::json!({ "path": path, "format": format })
        }
        LongAction::OpenVault {
            path,
            epoch,
            same_root,
        } => {
            let mut pending =
                iris_core::session::PendingVault::prepare_with(&path, epoch, cancel, same_root)?;
            let reconciled = pending.reconcile(cancel)?;
            let (info, retired2) = {
                let mut session = iris_core::coord::lock_session(&state.session)?;
                let info = pending.commit(&mut session, reconciled, cancel, run_id)?;
                (info, session.take_retired_watchers())
            };
            drop(retired2);
            // 新库（或同库重开）的运行时接线：换库先停用旧活动实例，再激活新库已启用且已准入的插件；
            // 同库重开不必停用（在途长任务继续跑，已活动的实例按幂等忽略）。
            reload_plugins_after_vault_open(state, same_root);
            serde_json::to_value(&info).map_err(|e| CoreError::Internal(e.to_string()))?
        }
    };
    Ok(CommandResult {
        ok: true,
        value: Some(value),
    })
}

/// 同步读取入口：测试与异步包装共用。
pub fn read_doc_request(state: &AppState, rel_path: &str) -> Result<DocContent, IpcError> {
    // v0.11.9 拆锁：`VaultSession` 只有一个 `PathBuf` 字段，`read_doc` 本就委托给吃
    // `&str` 的自由函数（`vault::read_doc`）——所以锁内只取 root 字符串即可，
    // `resolve_read_target` + `fs::read` + `blake3` + UTF-8 归一全在锁外。
    let root = {
        let session = iris_core::coord::lock_session(&state.session)?;
        session.vault()?.root_string()
    };
    Ok(iris_core::vault::read_doc(&root, rel_path)?)
}

/// 一次已登记的长任务运行：令牌 + 生效 runId + 计时线程的结束信号。
#[derive(Debug)]
struct PreparedRun {
    run_id: String,
    token: CancelToken,
    /// 计时线程用通道做可唤醒等待；任务结束 drop sender 后立刻退出。
    _done_tx: std::sync::mpsc::Sender<()>,
}

/// 登记一次长任务运行（M6-7D）。
///
/// 没有预算的普通命令不登记，返回 `Ok(None)`。**重复 runId 显式拒绝**（`INVALID_PARAMS`）
/// ——旧实现登记失败后静默降级为不可取消执行，取消入口失灵且无人察觉。
fn prepare_run(
    state: &AppState,
    request: &CommandRequest,
) -> Result<Option<PreparedRun>, IpcError> {
    let Some((desc, budget)) = commands::registry()
        .iter()
        .find(|d| d.id == request.id)
        .and_then(|d| execution_budget_ms(&d.id).map(|b| (d, b)))
    else {
        return Ok(None);
    };
    // 空 runId 会让互不相关的运行撞在一起（登记失败即被拒），按调用方错误拒绝。
    if request.run_id.as_deref().is_some_and(str::is_empty) {
        return Err(IpcError::from(CoreError::InvalidParams));
    }
    let run_id = request.run_id.clone().unwrap_or_else(auto_run_id);
    let token = CancelToken::new();
    let cancelable = desc.long_running && desc.cancelable;
    if !state.runs.register(
        &run_id,
        ActiveRun {
            token: token.clone(),
            cancelable,
        },
    ) {
        return Err(IpcError::from(CoreError::InvalidParams));
    }
    let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
    let timer_token = token.clone();
    std::thread::Builder::new()
        .name("iris-run-deadline".into())
        .spawn(move || {
            if done_rx
                .recv_timeout(std::time::Duration::from_millis(budget))
                .is_err()
            {
                timer_token.timeout();
            }
        })
        .ok();
    Ok(Some(PreparedRun {
        run_id,
        token,
        _done_tx: done_tx,
    }))
}

/// 唯一写命令：在阻塞线程执行，fsync 不占用 IPC 主线程。
#[tauri::command]
pub async fn command_execute(
    state: tauri::State<'_, AppState>,
    request: CommandRequest,
) -> Result<CommandResult, IpcError> {
    let state = (*state).clone();
    let run = prepare_run(&state, &request)?;
    let worker_token = run.as_ref().map(|r| r.token.clone());
    let worker_run_id = run.as_ref().map(|r| r.run_id.clone());
    let state_for_worker = state.clone();
    let joined = tauri::async_runtime::spawn_blocking(move || {
        // 有预算的长任务带令牌与 runId；普通命令走同步入口（无令牌、无 runId）。
        match worker_token.as_ref() {
            Some(token) => execute_request_with(
                &state_for_worker,
                request,
                Some(token),
                worker_run_id.as_deref(),
            ),
            None => execute_request(&state_for_worker, request),
        }
    })
    .await;
    // 无论 worker 是正常返回、报错还是 panic，都必须注销运行——否则 runId 永久占位
    // （重复即被拒），取消入口也会指向一个已经不存在的运行。
    if let Some(run) = run {
        state.runs.finish(&run.run_id);
    }
    joined.map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// M6-7 控制面：请求取消自己发起的可取消运行。受理不等于已经停住，
/// 原 `command_execute` 仍会以 `CANCELLED` 或更早的成功结果为准。
#[tauri::command]
pub fn command_cancel(state: tauri::State<'_, AppState>, run_id: String) -> CommandCancelResult {
    state.runs.cancel(&run_id)
}

/// M6-8D：活动插件贡献的命令 → `CommandDescriptor`（动态，不写进静态注册表）。
///
/// 插件命令在加载后并入命令清单、卸载（停用）后消失。manifest 只声明命令 ID，
/// 描述字段由宿主生成（title = 命令 ID，description = 插件命令）。
fn plugin_command_descriptors(state: &AppState) -> Vec<CommandDescriptor> {
    let mut out = Vec::new();
    for (plugin_id, contributions) in state.plugin_host().contributions() {
        for id in contributions.commands {
            out.push(CommandDescriptor {
                id,
                title: format!("插件命令 · {plugin_id}"),
                description: "插件命令".into(),
                visibility: iris_core::model::CommandVisibility::Public,
                origin: iris_core::commands::CommandOrigin::Plugin,
                milestone: "M6-8".into(),
                shortcut: None,
                when: None,
                params: Vec::new(),
                cancelable: false,
                long_running: false,
            });
        }
    }
    out
}

/// M6-8D：插件命令的宿主执行路径。
///
/// 命令 ID 由活动实例的贡献认领（`<pluginId>.` 前缀在 manifest 准入时已校验）；经
/// `PluginHost::invoke` 进插件线程，返回值即命令值（只返回数据，宿主不把返回值当作
/// UI 意图）。找不到认领者返回 `None`。**插件之间不能互调**：插件侧调用走
/// [`KernelHostApi`]，只认静态注册表的公共命令，到不了这里。
fn execute_plugin_command(
    state: &AppState,
    request: &CommandRequest,
) -> Option<Result<CommandResult, IpcError>> {
    let owner = state
        .plugin_host()
        .contributions()
        .into_iter()
        .find(|(_, c)| c.commands.iter().any(|id| id == &request.id))
        .map(|(id, _)| id)?;
    // 执行前现场复核「启用 + 准入」（与网关同一条准入路径）：插件被禁用或 manifest
    // 失效后，它的命令即便仍出现在活动实例的贡献里也不得执行。
    if let Err(reason) = plugin_still_admitted(state, &owner) {
        return Some(Err(IpcError::from(CoreError::PluginAccessDenied {
            reason,
            command: request.id.clone(),
            capabilities: Vec::new(),
        })));
    }
    let result = state
        .plugin_host()
        .invoke(&owner, &request.id, request.params.clone());
    Some(match result {
        Ok(value) => Ok(CommandResult {
            ok: true,
            value: Some(value),
        }),
        Err(e) => Err(plugin_runtime_error(e)),
    })
}

/// 插件当前是否仍「已启用 + 已准入」；拒绝时给出契约 §2 词表里的原因。
fn plugin_still_admitted(
    state: &AppState,
    plugin_id: &str,
) -> Result<(), iris_core::model::PluginDenyReason> {
    use iris_core::model::PluginDenyReason as R;
    let session = iris_core::coord::lock_session(&state.session).map_err(|_| R::NotAdmitted)?;
    let Ok(vault) = session.vault() else {
        return Err(R::PluginDisabled);
    };
    match iris_core::plugin::admit(
        vault.root(),
        plugin_id,
        iris_core::plugin::grants::app_data_dir(),
    ) {
        Ok(_) => Ok(()),
        Err(iris_core::plugin::AdmitError::Disabled) => Err(R::PluginDisabled),
        Err(iris_core::plugin::AdmitError::NotAdmitted(_)) => Err(R::NotAdmitted),
        Err(iris_core::plugin::AdmitError::GrantsUnavailable) => Err(R::NotAdmitted),
    }
}

/// M6-8G：围栏渲染器的现场准入（`plugins.md` §6「渲染器调用面」）。
///
/// 一次只做「启用 + 准入 + 声明归属 + `requires` 全部已授权」四项；不做缓存——每次
/// 渲染都要重新核对（契约反例：未复核授权就复用缓存结果）。返回已携带 manifest 声明
/// 的 [`iris_core::model::PluginAccess`]。
fn admit_render_call(
    state: &AppState,
    plugin_id: &str,
    renderer_id: &str,
) -> Result<iris_core::model::PluginAccess, IpcError> {
    use iris_core::model::PluginDenyReason as R;
    use iris_core::plugin::AdmitError;
    let root = {
        let session = iris_core::coord::lock_session(&state.session)?;
        match session.vault() {
            Ok(vault) => vault.root_string(),
            // 未开库：与其它插件入口同一口径（无启用名单 ⇒ plugin_disabled）。
            Err(_) => {
                return Err(IpcError::from(CoreError::PluginAccessDenied {
                    reason: R::PluginDisabled,
                    command: "plugin_render".to_string(),
                    capabilities: Vec::new(),
                }));
            }
        }
    };
    let access = iris_core::plugin::admit(
        std::path::Path::new(&root),
        plugin_id,
        iris_core::plugin::grants::app_data_dir(),
    )
    .map_err(|e| match e {
        AdmitError::Disabled => CoreError::PluginAccessDenied {
            reason: R::PluginDisabled,
            command: "plugin_render".to_string(),
            capabilities: Vec::new(),
        },
        AdmitError::NotAdmitted(_) => CoreError::PluginAccessDenied {
            reason: R::NotAdmitted,
            command: "plugin_render".to_string(),
            capabilities: Vec::new(),
        },
        AdmitError::GrantsUnavailable => CoreError::Unavailable,
    })?;
    let Some(renderer) = access.renderer(renderer_id) else {
        // 不属于该插件声明的渲染器 = 渲染器未注册（契约：RENDER_UNAVAILABLE）。
        return Err(CoreError::RenderUnavailable(format!("渲染器未注册：{renderer_id}")).into());
    };
    // `requires` 必须全部已授权（渲染器声明必含 `editor:decorate`，见 manifest 校验）。
    let missing: Vec<_> = renderer
        .requires
        .iter()
        .filter(|cap| !access.has(**cap))
        .copied()
        .collect();
    if !missing.is_empty() {
        return Err(CoreError::PluginAccessDenied {
            reason: R::CapabilityNotGranted,
            command: "plugin_render".to_string(),
            capabilities: missing,
        }
        .into());
    }
    Ok(access)
}

/// M6-8G：渲染调用被取消（撤权 / 禁用 / 停用）时对外回 `CANCELLED`（与网关同词）。
///
/// 契约的渲染错误码表没有单列取消：这不是「渲染器自己出错」，而是宿主撤下了这次调用，
/// 与 `net.*` 的取消同口径。前端据此丢弃占位、不呈现错误态。
fn render_runtime_error(e: iris_plugin_host::PluginRuntimeError) -> CoreError {
    use iris_plugin_host::PluginRuntimeError as E;
    match e {
        E::Timeout => CoreError::RenderTimeout,
        E::Cancelled => CoreError::RunCancelled,
        E::NotActive(_) => CoreError::RenderUnavailable("插件未激活".to_string()),
        E::InvokeUnavailable(_) => CoreError::RenderUnavailable("插件未导出 invoke".to_string()),
        E::Plugin(msg) => CoreError::RenderError(msg),
        other => CoreError::RenderError(other.to_string()),
    }
}

/// M6-8G：`plugin_render` 的实现体（同步；IPC 命令在 `spawn_blocking` 里调用它）。
///
/// 顺序：现场准入 → 取渲染名额（每插件 ≤2，满则 `RENDER_BUSY`）→ 插件线程
/// `invoke("render", {rendererId, info, source, doc})`（3 s）→ 宿主校验声明式树。
/// 名额由 RAII 守卫持有到本次调用结束（含任何提前返回）。
fn run_plugin_render(
    state: &AppState,
    plugin_id: &str,
    renderer_id: &str,
    doc: &str,
    info: &str,
    source: &str,
) -> Result<Value, IpcError> {
    admit_render_call(state, plugin_id, renderer_id)?;
    // 插件必须当前活跃：未激活 = RENDER_UNAVAILABLE（与「渲染器未注册」同一个码）。
    if !state.plugin_host().is_active(plugin_id) {
        return Err(CoreError::RenderUnavailable(format!("插件未激活：{plugin_id}")).into());
    }
    let Some(_permit) = state.try_begin_render(plugin_id) else {
        return Err(CoreError::RenderBusy.into());
    };
    let params = serde_json::json!({
        "rendererId": renderer_id,
        "info": info,
        "source": source,
        "doc": doc,
    });
    let value = state
        .plugin_host()
        .invoke_with_timeout(
            plugin_id,
            "render",
            params,
            std::time::Duration::from_secs(3),
        )
        .map_err(|e| IpcError::from(render_runtime_error(e)))?;
    // 顶层必须是一个 JSON 对象（契约：返回值非 JSON 对象 = RENDER_ERROR，不是树校验错）。
    if !value.is_object() {
        return Err(CoreError::RenderError("渲染器返回值不是 JSON 对象".to_string()).into());
    }
    if let Err(e) = iris_plugin_host::validate_tree(&value) {
        let core = match e.kind {
            iris_plugin_host::TreeErrorKind::Invalid => CoreError::RenderTreeInvalid {
                path: e.path,
                reason: e.reason.to_string(),
            },
            iris_plugin_host::TreeErrorKind::TooLarge => CoreError::RenderTooLarge {
                path: e.path,
                reason: e.reason.to_string(),
            },
        };
        return Err(core.into());
    }
    Ok(value)
}

/// M6-8G：围栏渲染器（只读 IPC，不注册为命令）。
///
/// 宿主在锁外 `spawn_blocking` 调插件线程（`invoke_with_timeout` 会阻塞等回复），
/// session 锁只在准入时短暂持有。
#[tauri::command]
pub async fn plugin_render(
    state: tauri::State<'_, AppState>,
    plugin_id: String,
    renderer_id: String,
    doc: String,
    info: String,
    source: String,
) -> Result<Value, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        run_plugin_render(&state, &plugin_id, &renderer_id, &doc, &info, &source)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// M6-8G：插槽贡献的现场准入（`plugins.md` §6「插槽调用面」）。
///
/// 一次只做「启用 + 准入 + 贡献属该插件 + `ui:slot` 已授权」四项；不做缓存。
/// 返回该贡献的声明（调用方不再需要时可忽略）。
fn admit_slot_call(
    state: &AppState,
    plugin_id: &str,
    contribution_id: &str,
) -> Result<iris_core::plugin::manifest::SlotDecl, IpcError> {
    use iris_core::model::PluginDenyReason as R;
    use iris_core::plugin::AdmitError;
    let root = {
        let session = iris_core::coord::lock_session(&state.session)?;
        match session.vault() {
            Ok(vault) => vault.root_string(),
            Err(_) => {
                return Err(IpcError::from(CoreError::PluginAccessDenied {
                    reason: R::PluginDisabled,
                    command: "plugin_slot_activate".to_string(),
                    capabilities: Vec::new(),
                }));
            }
        }
    };
    let access = iris_core::plugin::admit(
        std::path::Path::new(&root),
        plugin_id,
        iris_core::plugin::grants::app_data_dir(),
    )
    .map_err(|e| match e {
        AdmitError::Disabled => CoreError::PluginAccessDenied {
            reason: R::PluginDisabled,
            command: "plugin_slot_activate".to_string(),
            capabilities: Vec::new(),
        },
        AdmitError::NotAdmitted(_) => CoreError::PluginAccessDenied {
            reason: R::NotAdmitted,
            command: "plugin_slot_activate".to_string(),
            capabilities: Vec::new(),
        },
        AdmitError::GrantsUnavailable => CoreError::Unavailable,
    })?;
    let Some(slot) = access.slot(contribution_id) else {
        // 不属于该插件声明的插槽贡献 = 未注册（契约：SLOT_UNAVAILABLE）。
        return Err(
            CoreError::SlotUnavailable(format!("插槽贡献未注册：{contribution_id}")).into(),
        );
    };
    if !access.has(iris_core::model::Capability::UiSlot) {
        return Err(CoreError::PluginAccessDenied {
            reason: R::CapabilityNotGranted,
            command: "plugin_slot_activate".to_string(),
            capabilities: vec![iris_core::model::Capability::UiSlot],
        }
        .into());
    }
    Ok(slot.clone())
}

/// 插槽激活的运行时错误 → 契约错误码（`SLOT_ACTIVATE_*`）。
fn slot_runtime_error(e: iris_plugin_host::PluginRuntimeError) -> CoreError {
    use iris_plugin_host::PluginRuntimeError as E;
    match e {
        E::Timeout => CoreError::SlotActivateTimeout,
        // 停用 / 撤权 / 禁用打断在途调用：与网关同词（CANCELLED），不是插槽自己出错。
        E::Cancelled => CoreError::RunCancelled,
        E::NotActive(_) => CoreError::SlotUnavailable("插件未激活".to_string()),
        E::InvokeUnavailable(_) => CoreError::SlotUnavailable("插件未导出 invoke".to_string()),
        E::Plugin(msg) => CoreError::SlotActivateError(msg),
        other => CoreError::SlotActivateError(other.to_string()),
    }
}

/// M6-8G：`plugin_slot_activate` 的实现体（同步；IPC 命令在 `spawn_blocking` 里调用它）。
///
/// 顺序：现场准入 → 插件活跃 → `invoke("slot.activate", {contributionId})`（5 s）→ 成功返回
/// `null`。点击不写 vault：这条调用只走插件线程。
fn run_plugin_slot_activate(
    state: &AppState,
    plugin_id: &str,
    contribution_id: &str,
) -> Result<Value, IpcError> {
    let slot = admit_slot_call(state, plugin_id, contribution_id)?;
    if !state.plugin_host().is_active(plugin_id) {
        return Err(CoreError::SlotUnavailable(format!("插件未激活：{plugin_id}")).into());
    }
    let params = serde_json::json!({ "contributionId": slot.contribution_id });
    state
        .plugin_host()
        .invoke_with_timeout(
            plugin_id,
            "slot.activate",
            params,
            std::time::Duration::from_secs(5),
        )
        .map_err(|e| IpcError::from(slot_runtime_error(e)))?;
    Ok(Value::Null)
}

/// M6-8G：插槽激活（只读 IPC，不注册为命令）。
#[tauri::command]
pub async fn plugin_slot_activate(
    state: tauri::State<'_, AppState>,
    plugin_id: String,
    contribution_id: String,
) -> Result<Value, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        run_plugin_slot_activate(&state, &plugin_id, &contribution_id)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// `PluginRuntimeError` → `CoreError` 的 IPC 错误码映射。
fn plugin_runtime_error(e: iris_plugin_host::PluginRuntimeError) -> IpcError {
    use iris_plugin_host::PluginRuntimeError as E;
    let core = match e {
        E::Timeout => CoreError::RunTimedOut,
        E::Cancelled => CoreError::RunCancelled,
        E::NotActive(_) => CoreError::Unavailable,
        E::InvokeUnavailable(_) => CoreError::NotImplemented,
        other => CoreError::Internal(other.to_string()),
    };
    IpcError::from(core)
}

/// 管理命令成功后需要取消在途运行的插件：`app.pluginRevoke`，或 `app.pluginSetEnabled`
/// 且 `enabled = false`。其余命令（含授权、启用）返回 `None`。
fn plugin_to_cancel_after(request: &CommandRequest) -> Option<String> {
    let plugin_id = request.params.get("pluginId")?.as_str()?;
    let cancels = match request.id.as_str() {
        "app.pluginRevoke" => true,
        "app.pluginSetEnabled" => {
            request.params.get("enabled").and_then(Value::as_bool) == Some(false)
        }
        _ => false,
    };
    cancels.then(|| plugin_id.to_string())
}

/// 按当前 vault 的 `plugins.enabled` 与静态准入结论，把该激活的插件接上运行时。
///
/// 只在开库成功与 `app.pluginSetEnabled(enabled = true)` 成功之后调用，且调用时
/// session 锁已释放：读 manifest / 准入走磁盘，激活会阻塞到插件就绪或超时。
/// **激活失败只记日志、不冒泡**——启停状态已由注册表决定，插件自身的问题不得让开库失败。
/// 安全模式下不激活任何插件（契约 §8：不加载、不执行、不贡献）。
///
/// `only` 用于单插件启停：只处理该插件；`None` 处理全部已启用且已准入的插件。
fn activate_admitted_plugins(state: &AppState, only: Option<&str>) {
    if state.is_safe_mode() {
        return;
    }
    let root = {
        let Ok(session) = iris_core::coord::lock_session(&state.session) else {
            return;
        };
        let Ok(vault) = session.vault() else {
            return;
        };
        vault.root().to_path_buf()
    };
    let admission = iris_core::plugin::manifest::admit_all(&root);
    let enabled = iris_core::properties::load_registry(&root).plugins_enabled;
    let desired: Vec<_> = admission
        .admitted
        .into_iter()
        .filter(|m| enabled.iter().any(|id| id == &m.id))
        .collect();
    // 全量对账时，不再“已启用且已准入”的活动实例要停掉（外部改了 `iris.yaml` 后同库重开）。
    if only.is_none() {
        for active in state.plugin_host().active_plugins() {
            if !desired.iter().any(|m| m.id == active) {
                let _ = state.plugin_host().deactivate(&active);
            }
        }
    }
    for manifest in desired {
        if only.is_some_and(|id| id != manifest.id) {
            continue;
        }
        let plugin_root = root.join("plugins").join(&manifest.id);
        let spec = iris_plugin_host::PluginSpec {
            plugin_id: manifest.id.clone(),
            entry: plugin_root.join(&manifest.entry),
            plugin_root,
            contributions: iris_plugin_host::ContributionSet {
                commands: manifest.commands.clone(),
                renderers: manifest.renderers.iter().map(|r| r.id.clone()).collect(),
                slots: manifest
                    .slots
                    .iter()
                    .map(|s| s.contribution_id.clone())
                    .collect(),
                events: manifest.events.clone(),
            },
        };
        match state.plugin_host().activate(spec) {
            Ok(()) => {}
            // 同一插件已在活动（同库重开 / 重复启用）：激活是幂等的。
            Err(iris_plugin_host::PluginRuntimeError::AlreadyActive(_)) => {}
            Err(e) => tracing::warn!("插件 {} 激活失败：{e}", manifest.id),
        }
    }
}

/// 开库成功后的运行时接线：换库时先停用上一份活动实例（可能属于旧库），再按新库的
/// `plugins.enabled` 与准入结论激活。`deactivate_all` 会取消在途长任务，所以必须等
/// 提交完成后、session 锁已释放时调用；同库重开（`same_root`）不重复停用。
fn reload_plugins_after_vault_open(state: &AppState, same_root: bool) {
    if !same_root {
        state.plugin_host().deactivate_all();
    }
    activate_admitted_plugins(state, None);
}

/// `app.pluginSetEnabled` 成功后的运行时同步：
/// 停用即撤掉活动实例（撤回贡献并取消在途运行）；启用则在仍准入时重新激活。
fn sync_plugin_runtime_after_set_enabled(state: &AppState, plugin_id: &str, enabled: bool) {
    if enabled {
        activate_admitted_plugins(state, Some(plugin_id));
    } else if let Err(e) = state.plugin_host().deactivate(plugin_id)
        && !matches!(e, iris_plugin_host::PluginRuntimeError::NotActive(_))
    {
        tracing::warn!("停用插件 {plugin_id} 失败：{e}");
    }
}

/// 按 `when` 过滤命令（纯函数，便于测试）：内部命令对宿主可见。
///
/// v0.11.8：`registry()` 返回 `&'static [CommandDescriptor]`（`OnceLock` 缓存），所以
/// 这里要 `.cloned()`——本函数是 ⌘K 面板取数，不是命令分发热路径，克隆可接受。
pub fn filter_available(
    has_vault: bool,
    has_index: bool,
    context: Option<Value>,
) -> Vec<CommandDescriptor> {
    let ctx = context.unwrap_or(Value::Null);
    commands::registry()
        .iter()
        .filter(|d| commands::when_satisfied(d.when, has_vault, has_index, &ctx))
        .cloned()
        .collect()
}

/// 只读接口：返回当前可用命令（宿主视角；可见性只约束插件通道，宿主可列出全部命令）。
/// `context` 供 `when` 谓词评估：只含可用命令（S4 §4.1）。
#[tauri::command]
pub async fn command_list(
    state: tauri::State<'_, AppState>,
    context: Option<Value>,
) -> Result<Vec<CommandDescriptor>, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.11.9 拆锁：锁内只取两个 bool，`filter_available`（克隆 36 个描述符）
        // 在锁外做——⌘K 面板取数不该在索引重建期间阻塞。
        let (has_vault, has_index) = {
            let session = iris_core::coord::lock_session(&state.session)?;
            (session.has_vault(), session.has_index())
        };
        let mut commands = filter_available(has_vault, has_index, context);
        // M6-8D：活动插件贡献的命令动态并入命令清单（未加载时不出现）。
        commands.extend(plugin_command_descriptors(&state));
        Ok(commands)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：读取当前会话 vault 中的文档（S1）。
/// `rel_path` 为 vault 相对路径（m0 共用约定）。
#[tauri::command]
pub async fn doc_read(
    state: tauri::State<'_, AppState>,
    rel_path: String,
) -> Result<DocContent, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || read_doc_request(&state, &rel_path))
        .await
        .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：导出待预渲染资源清单（M3 S3，spec §2.8）——mermaid 围栏的
/// `key`（块地址）+ `source`（围栏源码）；渲染由外壳完成后经 `assets` 通道提交。
#[tauri::command]
pub async fn export_assets_get(
    state: tauri::State<'_, AppState>,
    doc: String,
) -> Result<Vec<serde_json::Value>, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.11.9 拆锁：只碰 vault 磁盘的只读命令，锁内只取 root 字符串。
        let root = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.vault()?.root_string()
        };
        let items = iris_core::session::export_assets_get_with(&root, &doc)?;
        Ok(items
            .into_iter()
            .map(|(key, source)| serde_json::json!({ "key": key, "source": source }))
            .collect())
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：vault 相对附件路径 → 绝对路径（S4 插图；前端经 `convertFileSrc` 转
/// asset URL）。asset 协议默认关闭且 scope 为空：这里在返回路径前只把该附件所在
/// 目录加入 scope（路径已由 `resolve_read_target` 做过 vault 边界校验）。
#[tauri::command]
pub async fn asset_url(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    rel: String,
) -> Result<Option<String>, IpcError> {
    use tauri::Manager;
    // v0.11.9：本命令此前是**唯一**在 async 运行时线程上直接 `session.lock()` 而不包
    // `spawn_blocking` 的（`resolve_read_target` 做 canonicalize + 逐段 symlink_metadata，
    // 是阻塞系统调用）。一份含 20 张插图的文档 = 20 次调用，索引重建期间它们会占住
    // tokio worker。现在锁内只取 root 字符串，路径解析在 spawn_blocking 里做。
    let state = (*state).clone();
    let path = tauri::async_runtime::spawn_blocking(move || -> Result<Option<String>, IpcError> {
        let root = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.vault()?.root_string()
        };
        Ok(iris_core::session::asset_url_with(&root, &rel)?)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))??;
    if let Some(p) = &path
        && let Some(parent) = std::path::Path::new(p).parent()
    {
        // 最小授权：只放行该附件所在目录；失败只影响插图加载，不升级为命令错误。
        let _ = app.asset_protocol_scope().allow_directory(parent, true);
    }
    Ok(path)
}

#[tauri::command]
pub async fn block_get(
    state: tauri::State<'_, AppState>,
    doc: String,
    address: String,
) -> Result<iris_core::index::BlockRecord, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.11.9 拆锁：session 锁内只取 (索引句柄, vault 根)，重活放锁外。
        // 冷开库期间（open_vault_impl 全程持 session 锁跑 reconcile）只读命令因此可用。
        let (index, _root) = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.read_parts()?
        };
        let index = index.ok_or_else(|| CoreError::IndexUnavailable("索引不可用".into()))?;
        Ok(iris_core::session::block_get_with(&index, &doc, &address)?)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：按 effective block ID 查询块（S0 §4.2）。
#[tauri::command]
pub async fn block_get_by_id(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<iris_core::index::BlockRecord, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.11.9 拆锁：session 锁内只取 (索引句柄, vault 根)，重活放锁外。
        // 冷开库期间（open_vault_impl 全程持 session 锁跑 reconcile）只读命令因此可用。
        let (index, _root) = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.read_parts()?
        };
        let index = index.ok_or_else(|| CoreError::IndexUnavailable("索引不可用".into()))?;
        Ok(iris_core::session::block_get_by_id_with(&index, &id)?)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：光标 UTF-16 偏移所在块（S2）。
#[tauri::command]
pub async fn block_at(
    state: tauri::State<'_, AppState>,
    doc: String,
    offset: usize,
) -> Result<iris_core::index::BlockRecord, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.11.9 拆锁：session 锁内只取 (索引句柄, vault 根)，重活放锁外。
        // 冷开库期间（open_vault_impl 全程持 session 锁跑 reconcile）只读命令因此可用。
        let (index, _root) = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.read_parts()?
        };
        let index = index.ok_or_else(|| CoreError::IndexUnavailable("索引不可用".into()))?;
        Ok(iris_core::session::block_at_with(&index, &doc, offset)?)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：文档大纲（S4 §4.1）。索引不可用返回 `INDEX_UNAVAILABLE`。
#[tauri::command]
pub async fn outline(
    state: tauri::State<'_, AppState>,
    doc: String,
) -> Result<Vec<iris_core::index::OutlineItem>, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.11.9 拆锁：session 锁内只取 (索引句柄, vault 根)，重活放锁外。
        // 冷开库期间（open_vault_impl 全程持 session 锁跑 reconcile）只读命令因此可用。
        let (index, _root) = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.read_parts()?
        };
        let index = index.ok_or_else(|| CoreError::IndexUnavailable("索引不可用".into()))?;
        Ok(iris_core::session::outline_with(&index, &doc)?)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：缺失附件（S4 §4.4）；不依赖索引，索引不可用时仍可用。
#[tauri::command]
pub async fn missing_assets(
    state: tauri::State<'_, AppState>,
    doc: String,
) -> Result<Vec<iris_core::resolver::AssetRef>, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.11.9 拆锁：只碰 vault 磁盘的只读命令，锁内只取 root 字符串。
        let root = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.vault()?.root_string()
        };
        Ok(iris_core::session::missing_assets_with(&root, &doc)?)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：非法/逃逸 Markdown 链接（S6 E8）。
#[tauri::command]
pub async fn invalid_links(
    state: tauri::State<'_, AppState>,
    doc: String,
) -> Result<Vec<iris_core::resolver::AssetRef>, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.11.9 拆锁：只碰 vault 磁盘的只读命令，锁内只取 root 字符串。
        let root = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.vault()?.root_string()
        };
        Ok(iris_core::session::invalid_links_with(&root, &doc)?)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：文件清单（S5 §4.1）。`folder` 缺省列全库；附件只列不算索引。
#[tauri::command]
pub async fn file_list(
    state: tauri::State<'_, AppState>,
    folder: Option<String>,
) -> Result<iris_core::vault::FileList, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.11.9 拆锁：锁内只取 (索引句柄, vault 根)，重活放锁外。
        let (index, root) = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.read_parts()?
        };
        Ok(iris_core::session::file_list_with(
            &root,
            index.as_ref(),
            folder.as_deref(),
        )?)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：`[[` 补全候选（S2）。
#[tauri::command]
pub async fn link_candidates(
    state: tauri::State<'_, AppState>,
    doc: String,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<iris_core::index::LinkCandidate>, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.11.9 拆锁：session 锁内只取 (索引句柄, vault 根)，重活放锁外。
        let (index, _root) = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.read_parts()?
        };
        let index = index.ok_or_else(|| CoreError::IndexUnavailable("索引不可用".into()))?;
        Ok(iris_core::session::link_candidates_with(
            &index,
            &doc,
            &query,
            limit.unwrap_or(20),
        )?)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：来源文档的链接（S1）。索引不可用返回 `INDEX_UNAVAILABLE`。
#[tauri::command]
pub async fn links_for_source(
    state: tauri::State<'_, AppState>,
    doc: String,
) -> Result<Vec<iris_core::index::LinkRecord>, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.11.9 拆锁：session 锁内只取 (索引句柄, vault 根)，重活放锁外。
        // 冷开库期间（open_vault_impl 全程持 session 锁跑 reconcile）只读命令因此可用。
        let (index, _root) = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.read_parts()?
        };
        let index = index.ok_or_else(|| CoreError::IndexUnavailable("索引不可用".into()))?;
        Ok(iris_core::session::links_for_source_with(&index, &doc)?)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：目标文档/块的反链（S1）；含悬空记录。
#[tauri::command]
pub async fn backlinks_for(
    state: tauri::State<'_, AppState>,
    doc: String,
    block_id: Option<String>,
) -> Result<Vec<iris_core::index::LinkRecord>, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.11.9 拆锁：session 锁内只取 (索引句柄, vault 根)，重活放锁外。
        // 冷开库期间（open_vault_impl 全程持 session 锁跑 reconcile）只读命令因此可用。
        let (index, _root) = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.read_parts()?
        };
        let index = index.ok_or_else(|| CoreError::IndexUnavailable("索引不可用".into()))?;
        Ok(iris_core::session::backlinks_for_with(
            &index,
            &doc,
            block_id.as_deref(),
        )?)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：视图清单（M2 S2）。
#[tauri::command]
pub async fn views_list(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<iris_core::index::ViewListItem>, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.11.9 拆锁：session 锁内只取 (索引句柄, vault 根)，重活放锁外。
        // 冷开库期间（open_vault_impl 全程持 session 锁跑 reconcile）只读命令因此可用。
        let (index, _root) = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.read_parts()?
        };
        let index = index.ok_or_else(|| CoreError::IndexUnavailable("索引不可用".into()))?;
        Ok(iris_core::session::views_list_with(&index)?)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：视图查询（M2 S2）。查询语法错误经 `errors` 返回，不是 IPC 失败。
#[tauri::command]
pub async fn view_query(
    state: tauri::State<'_, AppState>,
    view_path: String,
) -> Result<iris_core::view::ViewQueryResult, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.4.1：只在 session 锁内取索引句柄与 vault 根，重活（读视图笔记 + 行集
        // 装配 + 求值）在锁外做——此前整段持锁会阻塞 doc.save 等全部 IPC，
        // 威胁 spec §4.1「单文档修改 <100ms 落盘」。
        let (index, root) = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.view_query_parts()?
        };
        Ok(iris_core::session::view_query_with(
            &index, &root, &view_path,
        )?)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：视图笔记模型（M5.5 B6b，ADR-0043 决定 7）。纯文件读，不要求索引可用。
#[tauri::command]
pub async fn view_note_model(
    state: tauri::State<'_, AppState>,
    view_path: String,
) -> Result<iris_core::view::ViewNoteModel, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        let root = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.view_note_root()?
        };
        Ok(iris_core::session::view_note_model_with(&root, &view_path)?)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：视图本地状态（M2 S3）。坏文件/缺失回默认。
#[tauri::command]
pub async fn view_state_get(
    state: tauri::State<'_, AppState>,
) -> Result<iris_core::view_state::ViewStateStore, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.11.9 拆锁：只碰 vault 磁盘的只读命令，锁内只取 root 字符串。
        let root = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.vault()?.root_string()
        };
        Ok(iris_core::session::view_state_get_with(&root)?)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：文档属性快照（M1b S1）。索引不可用 `INDEX_UNAVAILABLE`；
/// 文档不存在 `DOC_NOT_FOUND`；坏 frontmatter 经 `warnings` 返回可展示说明。
#[tauri::command]
pub async fn properties_get(
    state: tauri::State<'_, AppState>,
    doc: String,
) -> Result<iris_core::properties::PropertiesSnapshot, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.11.9 拆锁：session 锁内只取 (索引句柄, vault 根)，重活放锁外。
        // 冷开库期间（open_vault_impl 全程持 session 锁跑 reconcile）只读命令因此可用。
        let (index, root) = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.read_parts()?
        };
        let index = index.ok_or_else(|| CoreError::IndexUnavailable("索引不可用".into()))?;
        Ok(iris_core::session::properties_get_with(
            &index, &root, &doc,
        )?)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：类型注册表快照（M1b S1）。不依赖索引；
/// `iris.yaml` 缺失为空注册表；malformed 返回 `INVALID_REGISTRY`。
#[tauri::command]
pub async fn types_get(
    state: tauri::State<'_, AppState>,
) -> Result<iris_core::properties::TypesSnapshot, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.11.9 拆锁：只碰 vault 磁盘的只读命令，锁内只取 root 字符串。
        let root = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.vault()?.root_string()
        };
        Ok(iris_core::session::types_get_with(&root)?)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：插件准入快照（M6-8B）。启用列表来自 `iris.yaml`，授权来自宿主 app data；
/// 外壳围栏加载器据此准入，**不自建快照**（debt C9 尾句）。未打开 vault 时返回空快照。
///
/// M6-8H：安全模式下同样返回**空快照**——契约 §8「不加载、不执行、不贡献」，贡献面归零
/// 后插件围栏退化为代码块、状态栏不出现插件项；管理面仍走 `app.pluginList`，不受影响。
#[tauri::command]
pub async fn plugin_admission(
    state: tauri::State<'_, AppState>,
) -> Result<iris_core::plugin::PluginAdmission, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || plugin_admission_snapshot(&state))
        .await
        .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// `plugin_admission` 的实现体（同步；IPC 命令在 `spawn_blocking` 里调用它）。
fn plugin_admission_snapshot(
    state: &AppState,
) -> Result<iris_core::plugin::PluginAdmission, IpcError> {
    if state.is_safe_mode() {
        return Ok(empty_plugin_admission());
    }
    let root = {
        let session = iris_core::coord::lock_session(&state.session)?;
        session.vault().ok().map(|v| v.root_string())
    };
    Ok(match root {
        Some(root) => iris_core::plugin::admission_snapshot(
            std::path::Path::new(&root),
            iris_core::plugin::grants::app_data_dir(),
        ),
        None => empty_plugin_admission(),
    })
}

/// 空准入快照（未开库 / 安全模式共用）：宿主不给贡献，外壳就不呈现。
fn empty_plugin_admission() -> iris_core::plugin::PluginAdmission {
    iris_core::plugin::PluginAdmission {
        enabled_plugin_ids: Vec::new(),
        admitted_plugin_ids: Vec::new(),
        grants: Vec::new(),
        renderers: Vec::new(),
        slots: Vec::new(),
    }
}

/// 安全模式状态（`plugin_safe_mode` 的返回；`plugin_safe_mode_apply` 的返回在此两项之外
/// 另带 `purgedKeys` / `purgeError`）。
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PluginSafeModeState {
    /// 本次启动 / 本次会话是否处于安全模式。
    pub active: bool,
    /// 「下次以安全模式启动」标记是否已挂起。
    pub next_launch: bool,
}

/// 安全模式入口的返回（`plugin_safe_mode_apply`）。
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PluginSafeModeResult {
    pub active: bool,
    pub next_launch: bool,
    /// 「立即卸载全部」清掉的密钥条数（未执行清理时为 0）。
    pub purged_keys: usize,
    /// 密钥清理失败的原因（成功或未执行时为 `None`）；停用与安全模式**不回滚**。
    pub purge_error: Option<String>,
}

fn safe_mode_state(state: &AppState) -> PluginSafeModeState {
    PluginSafeModeState {
        active: state.is_safe_mode(),
        next_launch: iris_core::plugin::grants::app_data_dir()
            .is_some_and(crate::safe_mode::is_armed),
    }
}

/// secure-storage 内部错误 → 给用户看的中文原因（`SecretError` 没有 `Display`）。
fn secret_error_text(e: crate::secrets::SecretError) -> String {
    use crate::secrets::SecretError as E;
    match e {
        E::NotFound => "密钥不存在".to_string(),
        E::TooLarge(detail) => format!("密钥过大：{detail}"),
        E::InvalidKey(detail) => format!("键名非法：{detail}"),
        E::LimitReached => "每插件键数已达上限".to_string(),
        E::Unavailable(detail) => format!("系统密钥库不可用：{detail}"),
        E::InvalidParams(detail) => format!("参数非法：{detail}"),
    }
}

/// 「立即卸载全部」的密钥清理：只清**该 vault** 的插件密钥。
/// 失败以中文原因回报（调用方不回滚已完成的停用与安全模式）。
fn purge_vault_secrets(state: &AppState) -> Result<usize, String> {
    let root = {
        let session = iris_core::coord::lock_session(&state.session)
            .map_err(|e| format!("会话不可用：{e}"))?;
        session
            .vault()
            .map_err(|_| "未打开 vault：没有可清理的插件密钥".to_string())?
            .root()
            .to_path_buf()
    };
    let vault_id = iris_core::plugin::grants::vault_id(&root)
        .map_err(|e| format!("vault 身份不可解析：{e}"))?;
    state
        .host_api()
        .purge_vault_secrets(&vault_id)
        .map_err(|e| format!("密钥清理失败：{}", secret_error_text(e)))
}

/// 安全模式两个入口的实现体（M6-8H，契约 §8）。
///
/// - `nextLaunch`：挂起 / 取消「下次以安全模式启动」标记（宿主 app data；未初始化 → `UNAVAILABLE`）。
/// - `unloadAll`：「立即卸载全部」——顺序固定：① 停用全部实例（取消在途）② 本次会话进入
///   安全模式（不再激活）③ 清空该 vault 的插件密钥。**不改写** `iris.yaml` 的 `plugins.enabled`、
///   **不动**授权；密钥清理失败只回报原因，前两步不回滚。
fn apply_safe_mode(
    state: &AppState,
    action: &str,
    enabled: Option<bool>,
) -> Result<PluginSafeModeResult, IpcError> {
    let mut purged_keys = 0usize;
    let mut purge_error = None;
    match action {
        "nextLaunch" => {
            let enabled = enabled.ok_or_else(|| IpcError::from(CoreError::InvalidParams))?;
            let dir = iris_core::plugin::grants::app_data_dir()
                .ok_or_else(|| IpcError::from(CoreError::Unavailable))?;
            let written = if enabled {
                crate::safe_mode::arm(dir)
            } else {
                crate::safe_mode::disarm(dir)
            };
            written.map_err(|e| {
                IpcError::from(CoreError::Internal(format!("安全模式标记写入失败：{e}")))
            })?;
        }
        "unloadAll" => {
            state.plugin_host().deactivate_all();
            state.enter_safe_mode();
            match purge_vault_secrets(state) {
                Ok(n) => purged_keys = n,
                Err(reason) => purge_error = Some(reason),
            }
        }
        _ => return Err(IpcError::from(CoreError::InvalidParams)),
    }
    let PluginSafeModeState {
        active,
        next_launch,
    } = safe_mode_state(state);
    Ok(PluginSafeModeResult {
        active,
        next_launch,
        purged_keys,
        purge_error,
    })
}

/// 只读接口：安全模式状态（M6-8H）。
#[tauri::command]
pub async fn plugin_safe_mode(
    state: tauri::State<'_, AppState>,
) -> Result<PluginSafeModeState, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || Ok(safe_mode_state(&state)))
        .await
        .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 控制面：安全模式的两个入口（M6-8H）。参数与返回见 `docs/commands.md` 只读 IPC 表。
#[tauri::command]
pub async fn plugin_safe_mode_apply(
    state: tauri::State<'_, AppState>,
    action: String,
    enabled: Option<bool>,
) -> Result<PluginSafeModeResult, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || apply_safe_mode(&state, &action, enabled))
        .await
        .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：全文检索（M1b S4）。索引不可用 `INDEX_UNAVAILABLE`。
#[tauri::command]
pub async fn search_full_text(
    state: tauri::State<'_, AppState>,
    query: String,
    limit: Option<u64>,
) -> Result<Vec<iris_core::search::SearchHit>, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.11.9 拆锁：session 锁内只取 (索引句柄, vault 根)，重活放锁外。
        // 冷开库期间（open_vault_impl 全程持 session 锁跑 reconcile）只读命令因此可用。
        let (index, _root) = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.read_parts()?
        };
        let index = index.ok_or_else(|| CoreError::IndexUnavailable("索引不可用".into()))?;
        Ok(iris_core::session::search_with(
            &index,
            &query,
            limit.unwrap_or(50) as usize,
        )?)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：索引状态（S3）。
#[tauri::command]
pub async fn index_status(state: tauri::State<'_, AppState>) -> Result<IndexStatus, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.11.9 拆锁：锁内只取 (索引句柄, vault 根)，重活放锁外。
        let (index, root) = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.read_parts()?
        };
        let unavailable_reason = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.index_unavailable_reason().map(str::to_string)
        };
        Ok(iris_core::session::index_status_with(
            &root,
            index.as_ref(),
            unavailable_reason,
        )?)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：文档清单（查询 = 真相；树刷新与 S4 ⌘P 数据源）。
#[tauri::command]
pub async fn doc_list(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<iris_core::vault::DocMeta>, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.11.9 拆锁：锁内只取 (索引句柄, vault 根)，重活放锁外。
        let (index, root) = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.read_parts()?
        };
        Ok(iris_core::session::doc_list_with(&root, index.as_ref())?)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 只读接口：解析错误清单（状态栏可展开列表）。
#[tauri::command]
pub async fn index_errors(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<serde_json::Value>, IpcError> {
    let state = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        // v0.11.9 拆锁：锁内只取 (索引句柄, vault 根)。
        let (index, _root) = {
            let session = iris_core::coord::lock_session(&state.session)?;
            session.read_parts()?
        };
        Ok(iris_core::session::parse_errors_with(index.as_ref())?
            .into_iter()
            .map(|(path, message)| serde_json::json!({ "path": path, "message": message }))
            .collect())
    })
    .await
    .map_err(|e| IpcError::from(CoreError::Internal(e.to_string())))?
}

/// 测试钩子总开关。
///
/// v0.11.7：原先是 `cfg!(debug_assertions) && env`——release 即使设置环境变量也不可写盘。
/// 这条不变量**保持不变**：默认 release 构建仍然零钩子。新增的 `perf-probe` 特性是
/// 唯一例外，且必须显式开启（`cargo build --release --features perf-probe` /
/// `pnpm tauri build --release --no-bundle --features perf-probe`），用于让
/// 手动 GUI E1 验收（`perf-probe` 特性，见 spec §4.1） 拿到 spec §4.1 要求的 release 口径冷启动 / 内存 / 输入 P95。
///
/// **发布构建不得带本特性**：它让 `IRIS_TEST_HOOK=1` 的进程能把 marker 写进
/// `IRIS_EVIDENCE_DIR`（`test_marker`）并让 `test_config` 返回驱动配置。
fn test_hook_enabled() -> bool {
    (cfg!(debug_assertions) || cfg!(feature = "perf-probe"))
        && std::env::var("IRIS_TEST_HOOK").ok().as_deref() == Some("1")
}

/// 测试配置：vault/doc 自动打开、是否启用性能 trace。
#[tauri::command]
pub fn test_config() -> Result<Value, IpcError> {
    if !test_hook_enabled() {
        return Err(CoreError::Unavailable.into());
    }
    Ok(serde_json::json!({
        "hook": true,
        "vault": std::env::var("IRIS_TEST_VAULT").ok(),
        "doc": std::env::var("IRIS_TEST_DOC").ok(),
        "block": std::env::var("IRIS_TEST_BLOCK").ok(),
        "backlink_doc": std::env::var("IRIS_TEST_BACKLINK_DOC").ok(),
        "perf": std::env::var("IRIS_TEST_PERF").ok().as_deref() == Some("1"),
        "input": std::env::var("IRIS_TEST_INPUT").ok().as_deref() == Some("1"),
        // S4 E1：渲染稳定后把目标元素滚入视口（页边脚注等需要入镜的内容）
        "scroll_to": std::env::var("IRIS_TEST_SCROLL_TO").ok(),
        // S5 E1：表格组件操作序列（JSON：[{sel?/cell?, action}]），渲染稳定后执行并逐条上报
        "table_ops": std::env::var("IRIS_TEST_TABLE_OPS").ok(),
        // S6 E1：导出浮层驱动（`docx:<dest>` / `pdf:<dest>`），编辑器就绪后打开浮层
        "export_drive": std::env::var("IRIS_TEST_EXPORT_DRIVE").ok(),
        // M2 S1：无窗口环境下的降级 E1 驱动（同一 updateAppearance 路径）。
        "settings_drive": std::env::var("IRIS_TEST_SETTINGS_DRIVE").ok(),
        // M2 S4：无窗口 E1 抽样——视图查询 + tag: 过滤（`viewPath` 或 `viewPath|tag:<值>`）。
        "query_drive": std::env::var("IRIS_TEST_QUERY_DRIVE").ok(),
        // M2 S5：无窗口 E1 抽样——行创建 + 属性写回（`viewPath|field=value`）。
        "edit_drive": std::env::var("IRIS_TEST_EDIT_DRIVE").ok(),
    }))
}

/// marker 追加的串行锁（v0.7.1 S15）：并发 test_marker 必须逐行原子落盘。
static MARKER_LOCK: Mutex<()> = Mutex::new(());

/// 测试证据标记：一行 JSON 追加到 IRIS_EVIDENCE_DIR，目录必须在 vault 外。
#[tauri::command]
pub fn test_marker(
    state: tauri::State<'_, AppState>,
    step: String,
    data: Option<Value>,
) -> Result<(), IpcError> {
    if !test_hook_enabled() {
        return Err(CoreError::Unavailable.into());
    }
    let dir = std::env::var_os("IRIS_EVIDENCE_DIR")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or(CoreError::InvalidParams)?;
    std::fs::create_dir_all(&dir).map_err(CoreError::Io)?;
    let line = serde_json::json!({
        "step": step,
        "pid": std::process::id(),
        "elapsed_ms": state.started.elapsed().as_millis(),
        "data": data,
    });
    // v0.7.1 S15：整行先序列化成一个缓冲区，再在**全局锁**下做一次 append。
    // 此前用 `writeln!(f, "{line}")`——Display 会分多次 write 系统调用，两个并发
    // 的 test_marker（命令跑在线程池上）会互相咬合成一行坏 JSON：accept-m2-settings.sh
    // 实跑时 `json.loads` 报「Expecting property name enclosed in double quotes」，
    // 正是两个对象在 data 里相撞的位置。锁 + 单次 write_all 让每行原子落盘。
    let mut buf = serde_json::to_vec(&line).map_err(|_| CoreError::InvalidParams)?;
    buf.push(b'\n');
    let _guard = MARKER_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("markers.jsonl"))
        .map_err(CoreError::Io)?;
    use std::io::Write as _;
    f.write_all(&buf).map_err(CoreError::Io)?;
    Ok(())
}

/// 内核事件 → Tauri 事件（事件 = 失效信号，载荷最小化）。
pub fn attach_event_bridge(app_handle: tauri::AppHandle, state: &AppState) {
    use iris_core::event::KernelEvent;
    use tauri::Emitter;
    // M6-8G：内核事件的插件侧投递走同一座桥（只 clone `Arc<PluginHost>`，不 clone AppState
    // ——sink 存在 session 里，持有 AppState 会形成引用环）。
    let plugin_host = state.plugin_host().clone();
    let mut session = iris_core::coord::lock_session_ignoring_poison(&state.session);
    session.attach_sink(std::sync::Arc::new(move |ev: KernelEvent| {
        let (name, payload) = match &ev {
            KernelEvent::IndexProgress {
                done,
                total,
                run_id,
            } => (
                "index.progress",
                serde_json::json!({ "done": done, "total": total, "runId": run_id }),
            ),
            KernelEvent::IndexReady {
                docs,
                blocks,
                run_id,
            } => (
                "index.ready",
                serde_json::json!({ "docs": docs, "blocks": blocks, "runId": run_id }),
            ),
            KernelEvent::IndexError {
                rel_path,
                message,
                run_id,
            } => (
                "index.error",
                serde_json::json!({ "relPath": rel_path, "message": message, "runId": run_id }),
            ),
            KernelEvent::DocChanged { rel_path, change } => (
                "doc.changed",
                serde_json::json!({ "relPath": rel_path, "change": change }),
            ),
            KernelEvent::LinksChanged { rel_path } => {
                ("links.changed", serde_json::json!({ "relPath": rel_path }))
            }
            KernelEvent::DocsChanged => ("docs.changed", serde_json::json!({})),
            KernelEvent::ExportProgress { phase, pct, run_id } => (
                "export.progress",
                serde_json::json!({ "phase": phase, "pct": pct, "runId": run_id }),
            ),
            KernelEvent::ExportDone {
                path,
                format,
                run_id,
            } => (
                "export.done",
                serde_json::json!({ "path": path, "format": format, "runId": run_id }),
            ),
        };
        // Tauri 事件名不允许点号；传输层用单一合法事件，逻辑名保留在载荷内。
        let _ = app_handle.emit(
            "iris:kernel",
            serde_json::json!({ "name": name, "payload": payload }),
        );
        // M6-8G：同一条事件广播给 manifest 声明了该订阅的活跃插件（入队只做非阻塞更新，
        // 不执行插件代码；载荷是最小失效信号，与 docs/commands.md 事件表同形）。
        plugin_host.emit_event(name, &payload);
    }));
}

#[cfg(test)]
mod tests {
    use super::{
        AppState, CommandCancelResult, CommandRequest, CommandResult, IpcError, KernelHostApi,
        PluginSafeModeResult, PluginSafeModeState, apply_safe_mode, dispatch_plugin_long,
        execute_request, execute_request_with, execution_budget_ms, plugin_admission_snapshot,
        plugin_command_descriptors, plugin_to_cancel_after, prepare_run, read_doc_request,
    };
    use iris_core::commands;
    use iris_core::error::CoreError;
    use iris_core::model::{Capability, PluginDenyReason};
    use iris_core::run::CancelToken;
    use serde_json::Value;
    use std::sync::Arc;
    use ts_rs::TS;

    #[test]
    fn ipc_error_code_comes_from_core_error() {
        let err: IpcError = CoreError::NotImplemented.into();
        assert_eq!(err.code, "NOT_IMPLEMENTED");
        assert_eq!(err.details, None);

        // 冲突携带 currentHash
        let err: IpcError = CoreError::WriteConflict {
            current: Some("abc".into()),
        }
        .into();
        assert_eq!(err.code, "WRITE_CONFLICT");
        assert_eq!(err.details.unwrap()["currentHash"], "abc");
    }

    #[test]
    fn ipc_envelope_shapes_match_contract() {
        let state = AppState::default();
        // 成功信封：{ ok: true, value }
        let ok = execute_request(
            &state,
            CommandRequest {
                id: "app.about".into(),
                params: serde_json::Value::Null,
                context: None,
                run_id: None,
            },
        )
        .unwrap();
        let json = serde_json::to_value(&ok).unwrap();
        assert_eq!(json["ok"], true);
        assert!(json.get("value").is_some());

        // 错误信封：{ code, message }，details 缺省时不出现
        let err_json = serde_json::to_value(IpcError::from(CoreError::NotImplemented)).unwrap();
        assert_eq!(err_json["code"], "NOT_IMPLEMENTED");
        assert!(err_json["message"].is_string());
        assert!(err_json.get("details").is_none());
    }

    #[test]
    fn plugin_denial_is_a_structured_ipc_error() {
        let err: IpcError = CoreError::PluginAccessDenied {
            reason: PluginDenyReason::CapabilityNotGranted,
            command: "doc.delete".into(),
            capabilities: vec![Capability::FsWrite],
        }
        .into();
        assert_eq!(err.code, "PLUGIN_ACCESS_DENIED");
        let details = err.details.unwrap();
        assert_eq!(details["reason"], "capability_not_granted");
        assert_eq!(details["command"], "doc.delete");
        assert_eq!(details["capabilities"], serde_json::json!(["fs-write"]));
    }

    #[test]
    fn command_execute_dispatches() {
        let state = AppState::default();
        let ok = execute_request(
            &state,
            CommandRequest {
                id: "app.openSettings".into(),
                params: serde_json::Value::Null,
                context: None,
                run_id: None,
            },
        )
        .unwrap();
        assert!(ok.ok);
        let value = ok.value.unwrap();
        assert_eq!(value["action"], "openSettings");

        let err = execute_request(
            &state,
            CommandRequest {
                id: "app.nope".into(),
                params: serde_json::Value::Null,
                context: None,
                run_id: None,
            },
        )
        .unwrap_err();
        assert_eq!(err.code, "INVALID_COMMAND");
    }

    #[test]
    fn filter_available_respects_vault_and_index_when() {
        use super::filter_available;
        let ids = |has_vault: bool, has_index: bool, ctx: Option<serde_json::Value>| {
            filter_available(has_vault, has_index, ctx)
                .into_iter()
                .map(|d| d.id)
                .collect::<Vec<_>>()
        };

        let none = ids(false, false, None);
        assert!(none.contains(&"app.about".to_string()));
        // 应用级设置命令无 vault 亦可执行（M2 S1）。
        assert!(none.contains(&"app.openSettings".to_string()));
        assert!(!none.contains(&"doc.create".to_string()));
        assert!(!none.contains(&"index.rebuild".to_string()));

        let vault = ids(true, false, None);
        assert!(vault.contains(&"doc.create".to_string()));
        assert!(vault.contains(&"doc.openQuickly".to_string()));
        assert!(
            vault.contains(&"view.state".to_string()),
            "S3 视图本地状态需要 vault"
        );
        assert!(!vault.contains(&"index.rebuild".to_string()));

        let index = ids(
            true,
            true,
            Some(serde_json::json!({ "hasDoc": true, "isDirty": false })),
        );
        assert!(index.contains(&"index.rebuild".to_string()));
        assert!(index.contains(&"doc.save".to_string()));
        assert!(index.contains(&"doc.reload".to_string()));
    }

    #[test]
    fn state_holds_session_between_commands() {
        use std::fs;

        let root = std::env::temp_dir().join(format!(
            "iris-ipc-state-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("a.md"), b"hello").unwrap();

        let state = AppState::default();
        // 未打开 vault：读接口报 VAULT_NOT_FOUND
        assert_eq!(
            read_doc_request(&state, "a.md").unwrap_err().code,
            "VAULT_NOT_FOUND"
        );

        execute_request(
            &state,
            CommandRequest {
                id: "app.openVault".into(),
                params: serde_json::json!({ "path": root.to_str().unwrap() }),
                context: None,
                run_id: None,
            },
        )
        .unwrap();

        let doc = read_doc_request(&state, "a.md").unwrap();
        assert_eq!(doc.text, "hello");
        let _ = fs::remove_dir_all(&root);
    }

    /// ts-rs 导出 IPC 类型到前端绑定目录。
    #[test]
    fn export_ts_bindings() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/ipc/bindings");
        std::fs::create_dir_all(&dir).unwrap();
        CommandRequest::export_all_to(&dir).unwrap();
        CommandResult::export_all_to(&dir).unwrap();
        CommandCancelResult::export_all_to(&dir).unwrap();
        IpcError::export_all_to(&dir).unwrap();
        // M6-8G：声明式渲染树（`iris-plugin-host` 单一真相，host 类型导出到同一目录）。
        iris_plugin_host::RenderNode::export_all_to(&dir).unwrap();
        // M6-8H：安全模式状态与入口返回。
        PluginSafeModeState::export_all_to(&dir).unwrap();
        PluginSafeModeResult::export_all_to(&dir).unwrap();
    }

    /// 关窗依赖的 ACL 权限必须显式授予。
    /// `close()` 需要 allow-close；未 preventDefault 的 close-requested 会调用 destroy()，
    /// 需要 allow-destroy。二者都不在 core:window:default 里。
    /// `dialog:default` 已覆盖 confirm（它走 plugin:dialog|message）。
    #[test]
    fn capabilities_grant_close_and_confirm() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("capabilities")
            .join("default.json");
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let permissions = json["permissions"]
            .as_array()
            .expect("permissions 必须是数组")
            .iter()
            .map(|v| v.as_str().expect("permission 必须是字符串"))
            .collect::<Vec<_>>();

        assert!(permissions.contains(&"core:default"));
        assert!(permissions.contains(&"dialog:default"));
        assert!(
            permissions.contains(&"core:window:allow-close"),
            "缺少 core:window:allow-close：脏文档关窗会失败"
        );
        assert!(
            permissions.contains(&"core:window:allow-destroy"),
            "缺少 core:window:allow-destroy：未 preventDefault 的关窗会失败"
        );
        assert!(
            permissions.contains(&"core:window:allow-minimize"),
            "缺少 core:window:allow-minimize：Windows 自绘标题栏的最小化按钮会失败"
        );
        assert!(
            permissions.contains(&"core:window:allow-toggle-maximize"),
            "缺少 core:window:allow-toggle-maximize：Windows 自绘标题栏的最大化/还原按钮会失败"
        );
        // 边界：不得借此引入文件系统或网络权限
        for forbidden in ["fs:", "http:", "network"] {
            assert!(
                !permissions.iter().any(|p| p.contains(forbidden)),
                "capabilities 不应包含 {forbidden}"
            );
        }
    }

    fn temp_docs_vault(tag: &str, docs: usize) -> std::path::PathBuf {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "iris-b4-{tag}-{}-{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&root).unwrap();
        for i in 0..docs {
            std::fs::write(
                root.join(format!("doc{i:04}.md")),
                format!("# doc{i}\n\nB4 body {i}\n"),
            )
            .unwrap();
        }
        root
    }

    fn open_vault_request(root: &std::path::Path) -> CommandRequest {
        CommandRequest {
            id: "app.openVault".into(),
            params: serde_json::json!({ "path": root.to_string_lossy() }),
            context: None,
            run_id: None,
        }
    }

    /// M6-7C：`app.openVault` 的候选构建与对账在 session 锁外——候选索引出现后，测试线程
    /// 取得 session 锁并取消令牌：会话仍是旧库（提交点前不安装），放锁后命令以 `CANCELLED`
    /// 结束、旧库原封不动。
    #[test]
    fn open_vault_candidate_runs_off_session_lock_and_commit_needs_it() {
        use std::time::{Duration, Instant};
        let old_root = temp_docs_vault("open-old", 3);
        let new_root = temp_docs_vault("open-new", 1500);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&old_root)).unwrap();

        let token = CancelToken::new();
        let state2 = state.clone();
        let token2 = token.clone();
        let request = open_vault_request(&new_root);
        let opener =
            std::thread::spawn(move || execute_request_with(&state2, request, Some(&token2), None));

        // 等候选索引文件出现：命令已过锁内阶段，候选正在锁外构建 / 对账。
        let index_db = new_root.join(".iris").join("index.sqlite3");
        let deadline = Instant::now() + Duration::from_secs(30);
        while !index_db.exists() {
            assert!(Instant::now() < deadline, "候选索引未在 30s 内出现");
            std::thread::sleep(Duration::from_millis(5));
        }
        // 持 session 锁：会话必须仍是旧库；此刻取消，提交点不可能成功。
        let guard = state.session.lock().unwrap();
        assert_eq!(
            guard.vault().unwrap().root(),
            old_root.as_path(),
            "提交点前不得安装候选"
        );
        token.cancel();
        drop(guard);

        let err = opener.join().unwrap().unwrap_err();
        assert_eq!(err.code, "CANCELLED");
        let session = state.session.lock().unwrap();
        assert_eq!(session.vault().unwrap().root(), old_root.as_path());
        assert!(
            session.vault().unwrap().read_doc("doc0000.md").is_ok(),
            "取消后旧库仍可读"
        );
        drop(session);
        let _ = std::fs::remove_dir_all(&old_root);
        let _ = std::fs::remove_dir_all(&new_root);
    }

    /// M6-7D：每个 `long_running` 命令都必须有预算——漏配会静默走无令牌、无超时的同步分支。
    #[test]
    fn every_long_running_command_has_a_budget() {
        for d in commands::registry().iter().filter(|d| d.long_running) {
            assert!(
                execution_budget_ms(&d.id).is_some(),
                "{} 是 long_running 但没有预算：会静默失去超时与取消",
                d.id
            );
        }
    }

    /// M6-7D：重复 runId 被显式拒绝（不再静默降级为不可取消执行）；无预算命令不登记。
    #[test]
    fn duplicate_run_id_is_rejected() {
        let state = AppState::default();
        let request = CommandRequest {
            id: "index.rebuild".into(),
            params: Value::Null,
            context: None,
            run_id: Some("dup-run".into()),
        };
        let first = prepare_run(&state, &request).unwrap();
        assert!(first.is_some(), "首次登记应成功");
        let err = prepare_run(&state, &request).unwrap_err();
        assert_eq!(err.code, "INVALID_PARAMS");
        // 登记被拒绝时不得留下可取消的运行
        assert!(state.runs.cancel("dup-run").accepted);
        drop(first);
        let empty = CommandRequest {
            id: "index.rebuild".into(),
            params: Value::Null,
            context: None,
            run_id: Some(String::new()),
        };
        assert_eq!(
            prepare_run(&state, &empty).unwrap_err().code,
            "INVALID_PARAMS",
            "空 runId 同样拒绝"
        );
        let plain = CommandRequest {
            id: "doc.create".into(),
            params: Value::Null,
            context: None,
            run_id: Some("dup-run".into()),
        };
        assert!(
            prepare_run(&state, &plain).unwrap().is_none(),
            "无预算的普通命令不登记运行"
        );
    }

    /// M6-7C：已取消的运行不得构建候选——旧库原封不动，新库从未安装。
    #[test]
    fn open_vault_cancel_before_candidate_keeps_previous_vault() {
        let old_root = temp_docs_vault("open-cancel-old", 2);
        let new_root = temp_docs_vault("open-cancel-new", 20);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&old_root)).unwrap();
        let token = CancelToken::new();
        token.cancel();
        let err = execute_request_with(&state, open_vault_request(&new_root), Some(&token), None)
            .unwrap_err();
        assert_eq!(err.code, "CANCELLED");
        let session = state.session.lock().unwrap();
        assert_eq!(session.vault().unwrap().root(), old_root.as_path());
        drop(session);
        let _ = std::fs::remove_dir_all(&old_root);
        let _ = std::fs::remove_dir_all(&new_root);
    }

    /// v0.12.11 / B4：`export.*` 在 session 锁外执行——导出进度 sink 阻塞时
    /// `doc_read` 仍可完成（旧实现 `commands::execute` 持 session 锁跑 Pandoc/Typst）。
    #[test]
    fn export_runs_outside_session_lock() {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc;
        use std::time::Duration;
        let root = temp_docs_vault("export", 1);
        let state = AppState::default();
        execute_request(
            &state,
            CommandRequest {
                id: "app.openVault".into(),
                params: serde_json::json!({ "path": root.to_string_lossy() }),
                context: None,
                run_id: None,
            },
        )
        .unwrap();
        let dest = std::env::temp_dir().join(format!(
            "iris-b4-export-{}-{}.typst",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let (started_tx, started_rx) = mpsc::channel::<()>();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let release_rx = std::sync::Mutex::new(release_rx);
        let first = Arc::new(AtomicBool::new(true));
        state
            .session
            .lock()
            .unwrap()
            .attach_sink(Arc::new(move |ev| {
                if matches!(ev, iris_core::event::KernelEvent::ExportProgress { .. })
                    && first.swap(false, Ordering::SeqCst)
                {
                    let _ = started_tx.send(());
                    let _ = release_rx.lock().unwrap().recv();
                }
            }));
        let state2 = state.clone();
        let dest_string = dest.to_string_lossy().to_string();
        let exporter = std::thread::spawn(move || {
            execute_request(
                &state2,
                CommandRequest {
                    id: "export.typst".into(),
                    params: serde_json::json!({ "doc": "doc0000.md", "dest": dest_string }),
                    context: None,
                    run_id: None,
                },
            )
        });
        started_rx
            .recv_timeout(Duration::from_secs(20))
            .expect("export 应发出 ExportProgress");
        let (doc_tx, doc_rx) = mpsc::channel();
        let state3 = state.clone();
        let reader = std::thread::spawn(move || {
            let _ = doc_tx.send(read_doc_request(&state3, "doc0000.md"));
        });
        let doc_res = doc_rx.recv_timeout(Duration::from_secs(4));
        let _ = release_tx.send(());
        drop(release_tx);
        let joined = exporter.join().unwrap();
        reader.join().unwrap();
        match doc_res {
            Ok(Ok(doc)) => assert!(doc.text.contains("B4 body 0")),
            Ok(Err(e)) => panic!("doc_read 失败：{e:?}"),
            Err(_) => panic!("export 阻塞了 doc_read（4s 内未返回）"),
        }
        assert!(joined.is_ok(), "export.typst 应成功：{joined:?}");
        assert!(dest.is_file(), "应生成 .typst 文件");
        let _ = std::fs::remove_file(&dest);
        let _ = std::fs::remove_dir_all(&root);
    }

    // —— M6-8D：公共命令开放、Actor::Plugin、插件命令命名空间 ——

    /// 进程级插件授权目录（`init_app_data_dir` 只成功一次）。授权按 vault 身份隔离。
    fn ensure_plugin_app_data() -> &'static std::path::Path {
        static DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
        DIR.get_or_init(|| {
            let p =
                std::env::temp_dir().join(format!("iris-plugin-appdata-{}", std::process::id()));
            std::fs::create_dir_all(&p).unwrap();
            let _ = iris_core::plugin::grants::init_app_data_dir(p.clone());
            p
        })
        .as_path()
    }

    const PLUGIN_ID: &str = "com.example.plugin";
    const PLUGIN_MANIFEST: &str = r#"{"id":"com.example.plugin","apiVersion":1,"entry":"entry.js","permissions":["fs-read","fs-write"],"commands":[{"id":"com.example.plugin.hello"}]}"#;

    fn plugin_fixture(root: &std::path::Path) {
        std::fs::write(
            root.join("iris.yaml"),
            "plugins:\n  enabled: [com.example.plugin]\n",
        )
        .unwrap();
        let dir = root.join("plugins").join(PLUGIN_ID);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("entry.js"),
            "export function invoke(method, params) { return { method, params }; }\n",
        )
        .unwrap();
        std::fs::write(dir.join("manifest.json"), PLUGIN_MANIFEST).unwrap();
    }

    #[test]
    fn kernel_host_api_runs_public_commands_as_the_plugin() {
        use iris_plugin_host::{HostApi, HostRequest};
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-api", 2);
        plugin_fixture(&root);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        let api = KernelHostApi::new(state.session.clone());
        let request = |method: &str, params: Value| HostRequest {
            plugin_id: PLUGIN_ID.to_string(),
            method: method.to_string(),
            params,
        };

        // 未授权 → 结构化拒绝（code + 契约词表的 reason + details）；无副作用。
        let err = api
            .call(request(
                "doc.create",
                serde_json::json!({ "folder": "", "name": "x.md" }),
            ))
            .unwrap_err();
        assert_eq!(err.code, "PLUGIN_ACCESS_DENIED");
        assert_eq!(err.reason.as_deref(), Some("capability_not_granted"));
        assert_eq!(err.details.as_ref().unwrap()["command"], "doc.create");
        assert!(err.details.as_ref().unwrap()["capabilities"].is_array());
        assert!(!root.join("x.md").exists());

        let store = iris_core::plugin::grants::GrantStore::new(app_data);
        store.grant(&root, PLUGIN_ID, Capability::FsRead).unwrap();
        // 读命令（fs-read）可用；没有 UI 上下文（context = null）也能用。
        let out = api
            .call(request(
                "search.fullText",
                serde_json::json!({ "query": "B4" }),
            ))
            .unwrap();
        assert!(out.is_array(), "search.fullText 应返回结果数组：{out}");

        // 写命令需要 fs-write。
        let err = api
            .call(request(
                "doc.create",
                serde_json::json!({ "folder": "", "name": "x.md" }),
            ))
            .unwrap_err();
        assert_eq!(err.code, "PLUGIN_ACCESS_DENIED");
        store.grant(&root, PLUGIN_ID, Capability::FsWrite).unwrap();
        api.call(request(
            "doc.create",
            serde_json::json!({ "folder": "", "name": "来自插件.md", "content": "hi" }),
        ))
        .unwrap();
        assert!(root.join("来自插件.md").is_file());

        // UI 上下文命令仍宿主专属（doc.rename 的 when 需要 HasDoc，且不在可达性表）。
        let err = api
            .call(request(
                "doc.rename",
                serde_json::json!({ "path": "doc0000.md", "newName": "renamed" }),
            ))
            .unwrap_err();
        assert_eq!(err.code, "PLUGIN_ACCESS_DENIED");
        assert!(root.join("doc0000.md").exists());

        // 内部命令对插件不可达。
        let err = api
            .call(request("app.pluginList", serde_json::json!({})))
            .unwrap_err();
        assert_eq!(err.code, "PLUGIN_ACCESS_DENIED");

        let _ = std::fs::remove_dir_all(&root);
    }

    // —— M6-8E：文件网关（fs / ext / data / cache）经同一 HostApi 分派 ——

    #[test]
    fn kernel_host_api_serves_gateway_methods_as_the_plugin() {
        use iris_plugin_host::{HostApi, HostRequest};
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-gateway", 1);
        plugin_fixture(&root);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        let api = KernelHostApi::new(state.session.clone());
        let request = |method: &str, params: Value| HostRequest {
            plugin_id: PLUGIN_ID.to_string(),
            method: method.to_string(),
            params,
        };
        let store = iris_core::plugin::grants::GrantStore::new(app_data);
        let doc = iris_core::vault::read_doc(root.to_str().unwrap(), "doc0000.md").unwrap();

        // 网关方法不进命令清单（静态注册表与插件贡献都不含）。
        for d in commands::registry() {
            assert!(!iris_core::plugin::gateway::is_method(&d.id));
        }
        assert!(
            plugin_command_descriptors(&state)
                .iter()
                .all(|d| !iris_core::plugin::gateway::is_method(&d.id))
        );

        // 未授权：读面也拒，command = 方法名，capabilities 只列缺的能力。
        let err = api
            .call(request(
                "fs.read",
                serde_json::json!({ "path": "doc0000.md" }),
            ))
            .unwrap_err();
        assert_eq!(err.code, "PLUGIN_ACCESS_DENIED");
        assert_eq!(err.reason.as_deref(), Some("capability_not_granted"));
        assert_eq!(err.details.as_ref().unwrap()["command"], "fs.read");
        assert_eq!(
            err.details.as_ref().unwrap()["capabilities"],
            serde_json::json!(["fs-read"])
        );

        // fs-read：读文档 / 列表 / ext.get / data.list。
        store.grant(&root, PLUGIN_ID, Capability::FsRead).unwrap();
        let out = api
            .call(request(
                "fs.read",
                serde_json::json!({ "path": "doc0000.md" }),
            ))
            .unwrap();
        assert_eq!(out["text"], "# doc0\n\nB4 body 0\n");
        assert_eq!(out["hash"], doc.hash);
        let out = api.call(request("fs.list", serde_json::json!({}))).unwrap();
        let paths: Vec<&str> = out["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["rel_path"].as_str().unwrap())
            .collect();
        assert_eq!(paths, vec!["doc0000.md"], "顶层 plugins/ 不在 fs.list 里");
        let out = api
            .call(request(
                "ext.get",
                serde_json::json!({ "doc": "doc0000.md" }),
            ))
            .unwrap();
        assert!(out["value"].is_null());
        assert_eq!(out["hash"], doc.hash);
        assert_eq!(
            api.call(request("data.list", serde_json::json!({})))
                .unwrap(),
            serde_json::json!({ "entries": [] })
        );
        // 写面仍被拒且零副作用。
        let err = api
            .call(request(
                "ext.set",
                serde_json::json!({ "doc": "doc0000.md", "value": 1, "expectedHash": doc.hash }),
            ))
            .unwrap_err();
        assert_eq!(err.reason.as_deref(), Some("capability_not_granted"));
        assert_eq!(
            err.details.as_ref().unwrap()["capabilities"],
            serde_json::json!(["fs-write"])
        );
        assert_eq!(
            std::fs::read_to_string(root.join("doc0000.md")).unwrap(),
            "# doc0\n\nB4 body 0\n"
        );

        // fs-write：ext.set → ext.get；data.write/read/delete；cache.write；冲突带 currentHash。
        store.grant(&root, PLUGIN_ID, Capability::FsWrite).unwrap();
        let out = api
            .call(request(
                "ext.set",
                serde_json::json!({ "doc": "doc0000.md", "value": ["a", "b"], "expectedHash": doc.hash }),
            ))
            .unwrap();
        assert_eq!(out["written"], true);
        let disk = iris_core::vault::read_doc(root.to_str().unwrap(), "doc0000.md").unwrap();
        assert_eq!(out["hash"], disk.hash);
        assert!(disk.text.contains(&format!("ext.{PLUGIN_ID}: [a, b]")));
        assert!(disk.text.contains("# doc0\n\nB4 body 0\n"), "正文原样保留");
        let out = api
            .call(request(
                "ext.get",
                serde_json::json!({ "doc": "doc0000.md" }),
            ))
            .unwrap();
        assert_eq!(out["value"], serde_json::json!(["a", "b"]));
        let out = api
            .call(request(
                "data.write",
                serde_json::json!({ "path": "k.txt", "text": "v" }),
            ))
            .unwrap();
        let hash = out["hash"].as_str().unwrap().to_string();
        assert_eq!(
            std::fs::read_to_string(root.join("plugins").join(PLUGIN_ID).join("data/k.txt"))
                .unwrap(),
            "v"
        );
        assert_eq!(
            api.call(request(
                "data.write",
                serde_json::json!({ "path": "k.txt", "text": "w" })
            ))
            .unwrap_err()
            .code,
            "DOC_EXISTS"
        );
        let err = api
            .call(request(
                "data.write",
                serde_json::json!({ "path": "k.txt", "text": "w", "expectedHash": "stale" }),
            ))
            .unwrap_err();
        assert_eq!(err.code, "WRITE_CONFLICT");
        assert_eq!(err.details.as_ref().unwrap()["currentHash"], hash);
        assert_eq!(
            api.call(request("data.read", serde_json::json!({ "path": "k.txt" })))
                .unwrap(),
            serde_json::json!({ "text": "v", "hash": hash })
        );
        let out = api
            .call(request(
                "data.write",
                serde_json::json!({ "path": "k.txt", "text": "w", "expectedHash": hash }),
            ))
            .unwrap();
        assert_eq!(
            api.call(request(
                "data.delete",
                serde_json::json!({ "path": "k.txt", "expectedHash": &out["hash"] })
            ))
            .unwrap(),
            serde_json::json!({ "deleted": true })
        );
        assert_eq!(
            api.call(request("data.read", serde_json::json!({ "path": "k.txt" })))
                .unwrap_err()
                .code,
            "NOT_FOUND"
        );
        // 目标消失后仍带旧 expectedHash：WRITE_CONFLICT 且 details.currentHash 为 null。
        let out = api
            .call(request(
                "data.write",
                serde_json::json!({ "path": "gone.txt", "text": "v" }),
            ))
            .unwrap();
        let gone = out["hash"].as_str().unwrap().to_string();
        std::fs::remove_file(root.join("plugins").join(PLUGIN_ID).join("data/gone.txt")).unwrap();
        let err = api
            .call(request(
                "data.write",
                serde_json::json!({ "path": "gone.txt", "text": "w", "expectedHash": gone }),
            ))
            .unwrap_err();
        assert_eq!(err.code, "WRITE_CONFLICT");
        assert!(
            err.details.as_ref().unwrap()["currentHash"].is_null(),
            "{:?}",
            err.details
        );
        // 无法无损读回的 ext 值：INVALID_PROPERTY 且文件不变。
        let before = std::fs::read(root.join("doc0000.md")).unwrap();
        assert_eq!(
            api.call(request(
                "ext.set",
                serde_json::json!({ "doc": "doc0000.md", "value": ["a, b"], "expectedHash": disk.hash }),
            ))
            .unwrap_err()
            .code,
            "INVALID_PROPERTY"
        );
        assert_eq!(std::fs::read(root.join("doc0000.md")).unwrap(), before);
        api.call(request(
            "cache.write",
            serde_json::json!({ "path": "c/idx", "text": "c" }),
        ))
        .unwrap();
        assert_eq!(
            api.call(request("cache.list", serde_json::json!({})))
                .unwrap()["entries"][0]["path"],
            "c/idx"
        );

        // 未知方法 / 大小写不符仍是 INVALID_COMMAND；参数错误 INVALID_PARAMS；越界 INVALID_PATH。
        for m in ["fs.write", "FS.READ", "data"] {
            assert_eq!(
                api.call(request(m, serde_json::json!({})))
                    .unwrap_err()
                    .code,
                "INVALID_COMMAND",
                "{m}"
            );
        }
        assert_eq!(
            api.call(request("fs.read", serde_json::json!({})))
                .unwrap_err()
                .code,
            "INVALID_PARAMS"
        );
        assert_eq!(
            api.call(request(
                "data.read",
                serde_json::json!({ "path": "../iris.yaml" })
            ))
            .unwrap_err()
            .code,
            "INVALID_PATH"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn plugin_javascript_reaches_the_gateway_through_iris_call() {
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-gateway-js", 1);
        plugin_fixture(&root);
        // 真实入口：每个 method 走一条 iris.call；拒绝以 {code, reason, details} 回传。
        std::fs::write(
            root.join("plugins").join(PLUGIN_ID).join("entry.js"),
            r#"
async function attempt(method, params) {
  try { return { ok: true, value: await iris.call(method, params) }; }
  catch (e) { return { ok: false, code: e.code, reason: e.reason ?? null, details: e.details ?? null }; }
}
export async function invoke(method, params) {
  switch (method) {
    case "read": return attempt("fs.read", { path: "doc0000.md" });
    case "ext": {
      const got = await attempt("ext.get", { doc: "doc0000.md" });
      if (!got.ok) return got;
      return attempt("ext.set", { doc: "doc0000.md", value: 7, expectedHash: got.value.hash });
    }
    case "put": {
      const w = await attempt("data.write", { path: params.path, text: params.text });
      if (!w.ok) return w;
      return attempt("data.read", { path: params.path });
    }
    case "conflict": return attempt("data.write", { path: "k.txt", text: "x", expectedHash: "stale" });
    case "unrepresentable": {
      const got = await attempt("ext.get", { doc: "doc0000.md" });
      if (!got.ok) return got;
      return attempt("ext.set", { doc: "doc0000.md", value: ["a, b"], expectedHash: got.value.hash });
    }
    case "unknown": return attempt("fs.write", { path: "doc0000.md" });
    default: return { method, params };
  }
}
"#,
        )
        .unwrap();
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        assert!(state.plugin_host().is_active(PLUGIN_ID), "开库后自动激活");
        let run = |method: &str, params: Value| {
            state
                .plugin_host()
                .invoke(PLUGIN_ID, method, params)
                .expect("插件 JS 应正常返回")
        };

        // 未授权：JS 侧拿到结构化拒绝。
        let out = run("read", serde_json::json!({}));
        assert_eq!(out["ok"], serde_json::json!(false));
        assert_eq!(out["code"], serde_json::json!("PLUGIN_ACCESS_DENIED"));
        assert_eq!(out["reason"], serde_json::json!("capability_not_granted"));
        assert_eq!(out["details"]["command"], serde_json::json!("fs.read"));

        let store = iris_core::plugin::grants::GrantStore::new(app_data);
        store.grant(&root, PLUGIN_ID, Capability::FsRead).unwrap();
        let out = run("read", serde_json::json!({}));
        assert_eq!(out["ok"], serde_json::json!(true));
        assert_eq!(
            out["value"]["text"],
            serde_json::json!("# doc0\n\nB4 body 0\n")
        );
        let out = run("ext", serde_json::json!({}));
        assert_eq!(
            out["code"],
            serde_json::json!("PLUGIN_ACCESS_DENIED"),
            "ext.set 需要 fs-write"
        );
        assert_eq!(
            out["details"]["capabilities"],
            serde_json::json!(["fs-write"])
        );

        store.grant(&root, PLUGIN_ID, Capability::FsWrite).unwrap();
        let out = run("ext", serde_json::json!({}));
        assert_eq!(out["ok"], serde_json::json!(true));
        assert_eq!(out["value"]["written"], serde_json::json!(true));
        assert!(
            std::fs::read_to_string(root.join("doc0000.md"))
                .unwrap()
                .contains(&format!("ext.{PLUGIN_ID}: 7"))
        );
        let out = run(
            "put",
            serde_json::json!({ "path": "s/note.txt", "text": "hello" }),
        );
        assert_eq!(out["value"]["text"], serde_json::json!("hello"));
        assert!(
            root.join("plugins")
                .join(PLUGIN_ID)
                .join("data/s/note.txt")
                .is_file()
        );
        // 冲突带 currentHash；未知方法仍是 INVALID_COMMAND。
        std::fs::write(root.join("plugins").join(PLUGIN_ID).join("data/k.txt"), "x").unwrap();
        let out = run("conflict", serde_json::json!({}));
        assert_eq!(out["code"], serde_json::json!("WRITE_CONFLICT"));
        assert!(out["details"]["currentHash"].is_string());
        let out = run("unknown", serde_json::json!({}));
        assert_eq!(out["code"], serde_json::json!("INVALID_COMMAND"));
        // 无法无损读回的值在插件侧也是 INVALID_PROPERTY，且文档不变。
        let before = std::fs::read(root.join("doc0000.md")).unwrap();
        let out = run("unrepresentable", serde_json::json!({}));
        assert_eq!(out["code"], serde_json::json!("INVALID_PROPERTY"));
        assert_eq!(std::fs::read(root.join("doc0000.md")).unwrap(), before);
        // 网关写入不产生索引副作用：文档清单仍只有用户文档。
        let docs = iris_core::coord::lock_session(&state.session)
            .unwrap()
            .doc_list()
            .unwrap();
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].rel_path, "doc0000.md");
        let _ = std::fs::remove_dir_all(&root);
    }

    // —— M6-8F：网络网关（net.fetch）经同一 HostApi 分派 ——

    const NET_PLUGIN_ID: &str = "com.example.netplugin";
    const NET_PLUGIN_MANIFEST: &str = r#"{"id":"com.example.netplugin","apiVersion":1,"entry":"entry.js","permissions":["network"],"networkAllow":["api.example.com"],"commands":[{"id":"com.example.netplugin.hello"}]}"#;

    fn net_plugin_fixture(root: &std::path::Path) {
        std::fs::write(
            root.join("iris.yaml"),
            format!("plugins:\n  enabled: [{NET_PLUGIN_ID}]\n"),
        )
        .unwrap();
        let dir = root.join("plugins").join(NET_PLUGIN_ID);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("entry.js"),
            "export function invoke(method, params) { return { method, params }; }\n",
        )
        .unwrap();
        std::fs::write(dir.join("manifest.json"), NET_PLUGIN_MANIFEST).unwrap();
    }

    /// 脚本化响应：(状态码, 响应头, 响应体)。
    type NetStubResponse = (u16, Vec<(String, String)>, Vec<u8>);

    /// 脚本化传输：记录被请求的 URL，按脚本回放响应（不触真网络）。
    struct StubNetTransport {
        script: std::sync::Mutex<Vec<NetStubResponse>>,
        calls: std::sync::Mutex<Vec<String>>,
        delay: Option<std::time::Duration>,
    }

    impl StubNetTransport {
        fn new(script: Vec<NetStubResponse>) -> Arc<Self> {
            Arc::new(Self {
                script: std::sync::Mutex::new(script),
                calls: std::sync::Mutex::new(Vec::new()),
                delay: None,
            })
        }

        fn with_delay(mut self: Arc<Self>, delay: std::time::Duration) -> Arc<Self> {
            Arc::get_mut(&mut self).unwrap().delay = Some(delay);
            self
        }

        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl iris_plugin_host::net::Transport for StubNetTransport {
        fn send(
            &self,
            req: &iris_plugin_host::net::PreparedRequest,
            sink: &mut dyn iris_plugin_host::net::ResponseSink,
        ) -> Result<(), iris_plugin_host::net::TransportError> {
            self.calls.lock().unwrap().push(req.url.clone());
            if let Some(delay) = self.delay {
                std::thread::sleep(delay);
            }
            let next = {
                let mut script = self.script.lock().unwrap();
                if script.is_empty() {
                    None
                } else {
                    Some(script.remove(0))
                }
            };
            let Some((status, headers, body)) = next else {
                return Err(iris_plugin_host::net::TransportError::Network(
                    "stub 脚本已空".into(),
                ));
            };
            sink.on_headers(status, &headers)
                .map_err(iris_plugin_host::net::TransportError::Stopped)?;
            sink.on_chunk(&body)
                .map_err(iris_plugin_host::net::TransportError::Stopped)?;
            Ok(())
        }
    }

    /// 固定答案解析器（返回公网地址，避免触真 DNS）。
    struct StubNetResolver {
        addrs: Vec<iris_plugin_host::net::IpAddr>,
    }

    impl iris_plugin_host::net::Resolver for StubNetResolver {
        fn resolve(&self, _host: &str) -> Result<Vec<iris_plugin_host::net::IpAddr>, String> {
            Ok(self.addrs.clone())
        }
    }

    fn stub_net_gateway(transport: Arc<StubNetTransport>) -> Arc<iris_plugin_host::NetGateway> {
        let addrs = vec![
            "93.184.216.34"
                .parse::<iris_plugin_host::net::IpAddr>()
                .unwrap(),
        ];
        Arc::new(iris_plugin_host::NetGateway::with_parts(
            transport,
            Arc::new(StubNetResolver { addrs }),
        ))
    }

    fn ok_response(body: &str) -> NetStubResponse {
        (
            200,
            vec![("content-type".into(), "text/plain".into())],
            body.as_bytes().to_vec(),
        )
    }

    #[test]
    fn kernel_host_api_serves_net_fetch_as_the_plugin() {
        use iris_plugin_host::{HostApi, HostRequest};
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-net", 1);
        net_plugin_fixture(&root);
        let transport = StubNetTransport::new(vec![ok_response("hello"), ok_response("second")]);
        let state = AppState::with_net(stub_net_gateway(transport.clone()));
        execute_request(&state, open_vault_request(&root)).unwrap();
        let api =
            KernelHostApi::with_net(state.session.clone(), stub_net_gateway(transport.clone()));
        let request = |method: &str, params: Value| HostRequest {
            plugin_id: NET_PLUGIN_ID.to_string(),
            method: method.to_string(),
            params,
        };
        let store = iris_core::plugin::grants::GrantStore::new(app_data);

        // 网关方法不进命令清单。
        for d in commands::registry() {
            assert!(!iris_plugin_host::net::is_method(&d.id));
        }
        assert!(
            plugin_command_descriptors(&state)
                .iter()
                .all(|d| !iris_plugin_host::net::is_method(&d.id))
        );

        // 未授权：零副作用（传输层一次都没被调用）。
        let err = api
            .call(request(
                "net.fetch",
                serde_json::json!({ "url": "https://api.example.com/v1" }),
            ))
            .unwrap_err();
        assert_eq!(err.code, "PLUGIN_ACCESS_DENIED");
        assert_eq!(err.reason.as_deref(), Some("capability_not_granted"));
        assert_eq!(err.details.as_ref().unwrap()["command"], "net.fetch");
        assert_eq!(
            err.details.as_ref().unwrap()["capabilities"],
            serde_json::json!(["network"])
        );
        assert!(transport.calls().is_empty(), "未授权不得发出任何请求");

        // 授权后：成功返回 status / headers / body / finalUrl / redirects。
        store
            .grant(&root, NET_PLUGIN_ID, iris_core::model::Capability::Network)
            .unwrap();
        let out = api
            .call(request(
                "net.fetch",
                serde_json::json!({ "url": "https://api.example.com/v1", "method": "POST", "body": "payload" }),
            ))
            .unwrap();
        assert_eq!(out["status"], 200);
        assert_eq!(out["body"], "hello");
        assert_eq!(out["finalUrl"], "https://api.example.com/v1");
        assert_eq!(out["redirects"], 0);
        assert_eq!(out["headers"][0]["name"], "content-type");
        assert_eq!(transport.calls(), vec!["https://api.example.com/v1"]);

        // 白名单外域名：NETWORK_DENIED + details.reason，且不发请求。
        let err = api
            .call(request(
                "net.fetch",
                serde_json::json!({ "url": "https://evil.test/" }),
            ))
            .unwrap_err();
        assert_eq!(err.code, "NETWORK_DENIED");
        assert_eq!(err.details.as_ref().unwrap()["reason"], "host_not_allowed");
        assert_eq!(transport.calls().len(), 1, "被拒的调用不得发出请求");

        // 未知方法 / 参数错误（仍授权时验证：缺能力先于参数校验拒绝）。
        assert_eq!(
            api.call(request("net.write", serde_json::json!({})))
                .unwrap_err()
                .code,
            "INVALID_COMMAND"
        );
        assert_eq!(
            api.call(request("net.fetch", serde_json::json!({})))
                .unwrap_err()
                .code,
            "INVALID_PARAMS"
        );

        // 撤权在下一次调用生效（且先于参数校验）。
        store
            .revoke(&root, NET_PLUGIN_ID, iris_core::model::Capability::Network)
            .unwrap();
        let err = api
            .call(request(
                "net.fetch",
                serde_json::json!({ "url": "https://api.example.com/v1" }),
            ))
            .unwrap_err();
        assert_eq!(err.reason.as_deref(), Some("capability_not_granted"));
        assert_eq!(transport.calls().len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn host_api_cancels_in_flight_network_calls_on_plugin_cancel() {
        use iris_plugin_host::{HostApi, HostRequest};
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-net-cancel", 1);
        net_plugin_fixture(&root);
        let transport = StubNetTransport::new(vec![ok_response("late")])
            .with_delay(std::time::Duration::from_millis(200));
        let state = AppState::with_net(stub_net_gateway(transport.clone()));
        execute_request(&state, open_vault_request(&root)).unwrap();
        let api = Arc::new(KernelHostApi::with_net(
            state.session.clone(),
            stub_net_gateway(transport.clone()),
        ));
        iris_core::plugin::grants::GrantStore::new(app_data)
            .grant(&root, NET_PLUGIN_ID, iris_core::model::Capability::Network)
            .unwrap();

        let handle = {
            let api = api.clone();
            std::thread::spawn(move || {
                api.call(HostRequest {
                    plugin_id: NET_PLUGIN_ID.to_string(),
                    method: "net.fetch".to_string(),
                    params: serde_json::json!({ "url": "https://api.example.com/slow" }),
                })
            })
        };
        // 等在途调用真正进入传输层再取消（避免竞态）。
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while transport.calls().is_empty() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(transport.calls().len(), 1, "在途调用应已进入传输层");
        api.cancel_plugin(NET_PLUGIN_ID);
        let err = handle.join().unwrap().unwrap_err();
        assert_eq!(err.code, "CANCELLED");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn plugin_javascript_reaches_the_network_gateway_through_iris_call() {
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-net-js", 1);
        net_plugin_fixture(&root);
        std::fs::write(
            root.join("plugins").join(NET_PLUGIN_ID).join("entry.js"),
            r#"
async function attempt(method, params) {
  try { return { ok: true, value: await iris.call(method, params) }; }
  catch (e) { return { ok: false, code: e.code, reason: e.reason ?? null, details: e.details ?? null }; }
}
export async function invoke(method, params) {
  switch (method) {
    case "fetch": return attempt("net.fetch", { url: params.url });
    case "unknown": return attempt("net.write", {});
    default: return { method, params };
  }
}
"#,
        )
        .unwrap();
        let transport = StubNetTransport::new(vec![ok_response("from-js")]);
        let state = AppState::with_net(stub_net_gateway(transport.clone()));
        execute_request(&state, open_vault_request(&root)).unwrap();
        assert!(
            state.plugin_host().is_active(NET_PLUGIN_ID),
            "开库后自动激活"
        );
        let run = |method: &str, params: Value| {
            state
                .plugin_host()
                .invoke(NET_PLUGIN_ID, method, params)
                .expect("插件 JS 应正常返回")
        };

        // 未授权：JS 侧拿到结构化拒绝。
        let out = run(
            "fetch",
            serde_json::json!({ "url": "https://api.example.com/v1" }),
        );
        assert_eq!(out["ok"], serde_json::json!(false));
        assert_eq!(out["code"], serde_json::json!("PLUGIN_ACCESS_DENIED"));
        assert_eq!(out["reason"], serde_json::json!("capability_not_granted"));
        assert_eq!(out["details"]["command"], serde_json::json!("net.fetch"));
        assert!(transport.calls().is_empty());

        iris_core::plugin::grants::GrantStore::new(app_data)
            .grant(&root, NET_PLUGIN_ID, iris_core::model::Capability::Network)
            .unwrap();
        let out = run(
            "fetch",
            serde_json::json!({ "url": "https://api.example.com/v1" }),
        );
        assert_eq!(out["ok"], serde_json::json!(true));
        assert_eq!(out["value"]["status"], serde_json::json!(200));
        assert_eq!(out["value"]["body"], serde_json::json!("from-js"));

        // 白名单外：NETWORK_DENIED + details.reason。
        let out = run("fetch", serde_json::json!({ "url": "https://evil.test/" }));
        assert_eq!(out["code"], serde_json::json!("NETWORK_DENIED"));
        assert_eq!(
            out["details"]["reason"],
            serde_json::json!("host_not_allowed")
        );

        // 未知方法仍是 INVALID_COMMAND。
        let out = run("unknown", serde_json::json!({}));
        assert_eq!(out["code"], serde_json::json!("INVALID_COMMAND"));
        let _ = std::fs::remove_dir_all(&root);
    }

    // —— M6-8F：secure-storage 网关（secrets.*）经同一 HostApi 分派 ——

    const SECRETS_PLUGIN_ID: &str = "com.example.secretsplugin";
    const SECRETS_PLUGIN_MANIFEST: &str = r#"{"id":"com.example.secretsplugin","apiVersion":1,"entry":"entry.js","permissions":["secure-storage"],"commands":[{"id":"com.example.secretsplugin.hello"}]}"#;

    /// `read_only = true` 时用 `dialect: 999` 造只读 vault（密钥与 vault 写无关，仍应可用）。
    fn secrets_plugin_fixture(root: &std::path::Path, read_only: bool) {
        let yaml = if read_only {
            format!("dialect: 999\nplugins:\n  enabled: [{SECRETS_PLUGIN_ID}]\n")
        } else {
            format!("plugins:\n  enabled: [{SECRETS_PLUGIN_ID}]\n")
        };
        std::fs::write(root.join("iris.yaml"), yaml).unwrap();
        let dir = root.join("plugins").join(SECRETS_PLUGIN_ID);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("entry.js"),
            "export function invoke(method, params) { return { method, params }; }\n",
        )
        .unwrap();
        std::fs::write(dir.join("manifest.json"), SECRETS_PLUGIN_MANIFEST).unwrap();
    }

    /// 递归扫一遍目录树，断言任何文件都不含 `needle`（密钥值不得落文件）。
    fn assert_no_secret_in_tree(root: &std::path::Path, needle: &str) {
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap().flatten() {
                let path = entry.path();
                if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    stack.push(path);
                } else if let Ok(text) = std::fs::read_to_string(&path) {
                    assert!(
                        !text.contains(needle),
                        "密钥值不得落文件：{}",
                        path.display()
                    );
                }
            }
        }
    }

    fn secrets_store() -> (
        Arc<crate::secrets::Secrets>,
        Arc<crate::secrets::MemoryKeychain>,
    ) {
        let dir = std::env::temp_dir().join(format!(
            "iris-ipc-secrets-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let keychain = Arc::new(crate::secrets::MemoryKeychain::new());
        (
            Arc::new(crate::secrets::Secrets::with_keychain(
                dir,
                keychain.clone(),
            )),
            keychain,
        )
    }

    #[test]
    fn kernel_host_api_serves_secrets_as_the_plugin() {
        use iris_plugin_host::{HostApi, HostRequest};
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-secrets", 1);
        secrets_plugin_fixture(&root, false);
        let (store, keychain) = secrets_store();
        let state = AppState::with_gateways(
            stub_net_gateway(StubNetTransport::new(vec![])),
            store.clone(),
        );
        execute_request(&state, open_vault_request(&root)).unwrap();
        let api = KernelHostApi::with_gateways(
            state.session.clone(),
            stub_net_gateway(StubNetTransport::new(vec![])),
            store.clone(),
        );
        let request = |method: &str, params: Value| HostRequest {
            plugin_id: SECRETS_PLUGIN_ID.to_string(),
            method: method.to_string(),
            params,
        };
        let grant_store = iris_core::plugin::grants::GrantStore::new(app_data);

        // 网关方法不进命令清单。
        for d in commands::registry() {
            assert!(!crate::secrets::is_method(&d.id));
        }
        assert!(
            plugin_command_descriptors(&state)
                .iter()
                .all(|d| !crate::secrets::is_method(&d.id))
        );

        // 未授权：零副作用（keychain 一个条目都没有）。
        let err = api
            .call(request(
                "secrets.set",
                serde_json::json!({ "key": "token", "value": "s3cret" }),
            ))
            .unwrap_err();
        assert_eq!(err.code, "PLUGIN_ACCESS_DENIED");
        assert_eq!(err.reason.as_deref(), Some("capability_not_granted"));
        assert_eq!(err.details.as_ref().unwrap()["command"], "secrets.set");
        assert_eq!(
            err.details.as_ref().unwrap()["capabilities"],
            serde_json::json!(["secure-storage"])
        );
        assert_eq!(keychain.len(), 0, "未授权不得写 keychain");

        // 授权后：set / get / list / delete 往返。
        grant_store
            .grant(
                &root,
                SECRETS_PLUGIN_ID,
                iris_core::model::Capability::SecureStorage,
            )
            .unwrap();
        assert_eq!(
            api.call(request(
                "secrets.set",
                serde_json::json!({ "key": "token", "value": "s3cret" })
            ))
            .unwrap(),
            serde_json::json!({ "stored": true })
        );
        assert_eq!(
            api.call(request(
                "secrets.get",
                serde_json::json!({ "key": "token" })
            ))
            .unwrap(),
            serde_json::json!({ "value": "s3cret" })
        );
        assert_eq!(
            api.call(request("secrets.list", serde_json::json!({})))
                .unwrap(),
            serde_json::json!({ "keys": ["token"] })
        );
        assert_eq!(keychain.len(), 1);
        // 值不落 vault、不落 `.iris`、不落任何文件：全库扫一遍不得出现密钥值。
        assert_no_secret_in_tree(&root, "s3cret");

        // 错误码。
        assert_eq!(
            api.call(request(
                "secrets.get",
                serde_json::json!({ "key": "missing" })
            ))
            .unwrap_err()
            .code,
            "SECRET_NOT_FOUND"
        );
        assert_eq!(
            api.call(request(
                "secrets.get",
                serde_json::json!({ "key": "../escape" })
            ))
            .unwrap_err()
            .code,
            "SECRET_INVALID_KEY"
        );
        assert_eq!(
            api.call(request("secrets.set", serde_json::json!({ "key": "k" })))
                .unwrap_err()
                .code,
            "INVALID_PARAMS"
        );
        assert_eq!(
            api.call(request(
                "secrets.set",
                serde_json::json!({ "key": "k", "value": "x".repeat(crate::secrets::MAX_VALUE_BYTES + 1) })
            ))
            .unwrap_err()
            .code,
            "SECRET_TOO_LARGE"
        );
        assert_eq!(
            api.call(request("secrets.write", serde_json::json!({})))
                .unwrap_err()
                .code,
            "INVALID_COMMAND"
        );

        // 删除后 keychain 清空。
        assert_eq!(
            api.call(request(
                "secrets.delete",
                serde_json::json!({ "key": "token" })
            ))
            .unwrap(),
            serde_json::json!({ "deleted": true })
        );
        assert_eq!(keychain.len(), 0);

        // vault 隔离：另一个 vault 读不到。
        api.call(request(
            "secrets.set",
            serde_json::json!({ "key": "token", "value": "vault-a" }),
        ))
        .unwrap();
        let other_root = temp_docs_vault("plugin-secrets-other", 1);
        secrets_plugin_fixture(&other_root, false);
        let other_state = AppState::with_gateways(
            stub_net_gateway(StubNetTransport::new(vec![])),
            store.clone(),
        );
        execute_request(&other_state, open_vault_request(&other_root)).unwrap();
        grant_store
            .grant(
                &other_root,
                SECRETS_PLUGIN_ID,
                iris_core::model::Capability::SecureStorage,
            )
            .unwrap();
        let other_api = KernelHostApi::with_gateways(
            other_state.session.clone(),
            stub_net_gateway(StubNetTransport::new(vec![])),
            store.clone(),
        );
        assert_eq!(
            other_api
                .call(HostRequest {
                    plugin_id: SECRETS_PLUGIN_ID.to_string(),
                    method: "secrets.get".to_string(),
                    params: serde_json::json!({ "key": "token" }),
                })
                .unwrap_err()
                .code,
            "SECRET_NOT_FOUND",
            "跨 vault 不得读到另一个 vault 的密钥"
        );
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&other_root);
    }

    #[test]
    fn secrets_work_on_a_read_only_vault() {
        use iris_plugin_host::{HostApi, HostRequest};
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-secrets-readonly", 1);
        secrets_plugin_fixture(&root, true);
        let (store, keychain) = secrets_store();
        let state = AppState::with_gateways(
            stub_net_gateway(StubNetTransport::new(vec![])),
            store.clone(),
        );
        execute_request(&state, open_vault_request(&root)).unwrap();
        assert!(
            state.session.lock().unwrap().ensure_writable().is_err(),
            "夹具应是只读 vault"
        );
        iris_core::plugin::grants::GrantStore::new(app_data)
            .grant(
                &root,
                SECRETS_PLUGIN_ID,
                iris_core::model::Capability::SecureStorage,
            )
            .unwrap();
        let api = KernelHostApi::with_gateways(
            state.session.clone(),
            stub_net_gateway(StubNetTransport::new(vec![])),
            store,
        );
        let request = |method: &str, params: Value| HostRequest {
            plugin_id: SECRETS_PLUGIN_ID.to_string(),
            method: method.to_string(),
            params,
        };
        assert_eq!(
            api.call(request(
                "secrets.set",
                serde_json::json!({ "key": "token", "value": "v" })
            ))
            .unwrap(),
            serde_json::json!({ "stored": true })
        );
        assert_eq!(
            api.call(request(
                "secrets.get",
                serde_json::json!({ "key": "token" })
            ))
            .unwrap(),
            serde_json::json!({ "value": "v" })
        );
        assert_eq!(keychain.len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn plugin_javascript_reaches_the_secrets_gateway_through_iris_call() {
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-secrets-js", 1);
        secrets_plugin_fixture(&root, false);
        std::fs::write(
            root.join("plugins").join(SECRETS_PLUGIN_ID).join("entry.js"),
            r#"
async function attempt(method, params) {
  try { return { ok: true, value: await iris.call(method, params) }; }
  catch (e) { return { ok: false, code: e.code, reason: e.reason ?? null, details: e.details ?? null }; }
}
export async function invoke(method, params) {
  switch (method) {
    case "set": return attempt("secrets.set", { key: params.key, value: params.value });
    case "get": return attempt("secrets.get", { key: params.key });
    case "list": return attempt("secrets.list", {});
    default: return { method, params };
  }
}
"#,
        )
        .unwrap();
        let (store, keychain) = secrets_store();
        let state = AppState::with_gateways(stub_net_gateway(StubNetTransport::new(vec![])), store);
        execute_request(&state, open_vault_request(&root)).unwrap();
        assert!(state.plugin_host().is_active(SECRETS_PLUGIN_ID));
        let run = |method: &str, params: Value| {
            state
                .plugin_host()
                .invoke(SECRETS_PLUGIN_ID, method, params)
                .expect("插件 JS 应正常返回")
        };

        // 未授权：结构化拒绝，keychain 零条目。
        let out = run(
            "set",
            serde_json::json!({ "key": "token", "value": "s3cret" }),
        );
        assert_eq!(out["ok"], serde_json::json!(false));
        assert_eq!(out["code"], serde_json::json!("PLUGIN_ACCESS_DENIED"));
        assert_eq!(out["reason"], serde_json::json!("capability_not_granted"));
        assert_eq!(out["details"]["command"], serde_json::json!("secrets.set"));
        assert_eq!(keychain.len(), 0);

        iris_core::plugin::grants::GrantStore::new(app_data)
            .grant(
                &root,
                SECRETS_PLUGIN_ID,
                iris_core::model::Capability::SecureStorage,
            )
            .unwrap();
        let out = run(
            "set",
            serde_json::json!({ "key": "token", "value": "s3cret" }),
        );
        assert_eq!(out["value"]["stored"], serde_json::json!(true));
        let out = run("get", serde_json::json!({ "key": "token" }));
        assert_eq!(out["value"]["value"], serde_json::json!("s3cret"));
        let out = run("list", serde_json::json!({}));
        assert_eq!(out["value"]["keys"], serde_json::json!(["token"]));
        let out = run("get", serde_json::json!({ "key": "missing" }));
        assert_eq!(out["code"], serde_json::json!("SECRET_NOT_FOUND"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn plugin_long_task_is_preempted_before_commit_without_side_effects() {
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-long", 2);
        plugin_fixture(&root);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        let store = iris_core::plugin::grants::GrantStore::new(app_data);
        for cap in [Capability::FsRead, Capability::FsWrite] {
            store.grant(&root, PLUGIN_ID, cap).unwrap();
        }
        let desc = commands::registry()
            .iter()
            .find(|d| d.id == "export.docx")
            .unwrap()
            .clone();
        type Preempt = Box<dyn Fn(&CancelToken)>;
        let preempts: Vec<(&str, Preempt)> = vec![
            (
                "CANCELLED",
                Box::new(|token: &CancelToken| {
                    let _ = token.cancel();
                }),
            ),
            (
                "TIMED_OUT",
                Box::new(|token: &CancelToken| {
                    let _ = token.timeout();
                }),
            ),
        ];
        for (expected, preempt) in preempts {
            let dest_dir = std::env::temp_dir().join(format!(
                "iris-plugin-long-dest-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir_all(&dest_dir).unwrap();
            let dest = dest_dir.join("out.docx");
            let params = serde_json::json!({
                "doc": "doc0000.md",
                "dest": dest.to_string_lossy(),
            });
            let token = CancelToken::new();
            preempt(&token);
            let err = dispatch_plugin_long(&state.session, PLUGIN_ID, &desc, &params, &token, None)
                .unwrap_err();
            assert_eq!(err.code(), expected, "preempt 终态：{err:?}");
            assert!(!dest.exists(), "抢占终态不得落导出目标");
            let leftovers: Vec<String> = std::fs::read_dir(&dest_dir)
                .map(|rd| {
                    rd.flatten()
                        .map(|e| e.file_name().to_string_lossy().to_string())
                        .filter(|n| n.contains(".iris-tmp-"))
                        .collect()
                })
                .unwrap_or_default();
            assert!(leftovers.is_empty(), "不得残留临时文件：{leftovers:?}");
            let _ = std::fs::remove_dir_all(&dest_dir);
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn plugin_can_export_through_the_off_lock_path() {
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-long-ok", 1);
        plugin_fixture(&root);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        let store = iris_core::plugin::grants::GrantStore::new(app_data);
        for cap in [Capability::FsRead, Capability::FsWrite] {
            store.grant(&root, PLUGIN_ID, cap).unwrap();
        }
        let desc = commands::registry()
            .iter()
            .find(|d| d.id == "export.docx")
            .unwrap()
            .clone();
        let dest_dir = std::env::temp_dir().join(format!(
            "iris-plugin-long-ok-dest-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dest_dir).unwrap();
        let dest = dest_dir.join("out.docx");
        let params = serde_json::json!({
            "doc": "doc0000.md",
            "dest": dest.to_string_lossy(),
            "assets": [],
        });
        let token = CancelToken::new();
        let out = dispatch_plugin_long(&state.session, PLUGIN_ID, &desc, &params, &token, None)
            .expect("插件长任务应走锁外分派成功");
        assert!(dest.is_file(), "应生成导出目标：{out}");
        assert_eq!(out["format"], "docx");
        let _ = std::fs::remove_dir_all(&dest_dir);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 契约 §2：撤权 / 禁用取消该插件在途未提交的运行——宿主侧的长任务令牌按插件登记，
    /// 管理命令成功后立即取消；提交点前被取消零副作用。
    #[test]
    fn revoke_or_disable_cancels_the_plugins_inflight_long_task() {
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-cancel", 1);
        plugin_fixture(&root);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        let store = iris_core::plugin::grants::GrantStore::new(app_data);
        for cap in [Capability::FsRead, Capability::FsWrite] {
            store.grant(&root, PLUGIN_ID, cap).unwrap();
        }
        let api = state.host_api().clone();
        let dest_dir = std::env::temp_dir().join(format!(
            "iris-plugin-cancel-dest-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dest_dir).unwrap();
        let dest = dest_dir.join("out.docx");
        let api2 = api.clone();
        let dest_string = dest.to_string_lossy().to_string();
        let worker = std::thread::spawn(move || {
            use iris_plugin_host::{HostApi, HostRequest};
            api2.call(HostRequest {
                plugin_id: PLUGIN_ID.to_string(),
                method: "export.docx".to_string(),
                params: serde_json::json!({ "doc": "doc0000.md", "dest": dest_string }),
            })
        });
        // 等到任务已登记在途（登记发生在任何副作用之前）。
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while api.inflight_count(PLUGIN_ID) == 0 {
            assert!(std::time::Instant::now() < deadline, "长任务应已登记在途");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        execute_request(
            &state,
            CommandRequest {
                id: "app.pluginRevoke".into(),
                params: serde_json::json!({ "pluginId": PLUGIN_ID, "capability": "fs-read" }),
                context: None,
                run_id: None,
            },
        )
        .unwrap();
        let err = worker.join().unwrap().unwrap_err();
        assert_eq!(err.code, "CANCELLED", "撤权应取消在途导出：{err:?}");
        assert!(!dest.exists(), "提交点前被取消不得落导出目标");
        assert_eq!(api.inflight_count(PLUGIN_ID), 0, "结束后登记应清空");

        // 禁用同样取消在途运行；启用与授权不取消。
        let req = |id: &str, params: Value| CommandRequest {
            id: id.into(),
            params,
            context: None,
            run_id: None,
        };
        assert_eq!(
            plugin_to_cancel_after(&req(
                "app.pluginSetEnabled",
                serde_json::json!({ "pluginId": PLUGIN_ID, "enabled": false })
            ))
            .as_deref(),
            Some(PLUGIN_ID)
        );
        assert!(
            plugin_to_cancel_after(&req(
                "app.pluginSetEnabled",
                serde_json::json!({ "pluginId": PLUGIN_ID, "enabled": true })
            ))
            .is_none()
        );
        assert!(
            plugin_to_cancel_after(&req(
                "app.pluginGrant",
                serde_json::json!({ "pluginId": PLUGIN_ID, "capability": "fs-read" })
            ))
            .is_none()
        );

        let _ = std::fs::remove_dir_all(&dest_dir);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 插件命令执行前现场复核「启用 + 准入」：禁用后即便实例仍在活动，命令也不得执行。
    #[test]
    fn plugin_command_execution_rechecks_enabled_state() {
        let root = temp_docs_vault("plugin-recheck", 1);
        plugin_fixture(&root);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        let plugin_dir = root.join("plugins").join(PLUGIN_ID);
        let run = |state: &AppState| {
            execute_request(
                state,
                CommandRequest {
                    id: "com.example.plugin.hello".into(),
                    params: serde_json::json!({}),
                    context: None,
                    run_id: None,
                },
            )
        };
        let set_enabled = |state: &AppState, enabled: bool| {
            execute_request(
                state,
                CommandRequest {
                    id: "app.pluginSetEnabled".into(),
                    params: serde_json::json!({ "pluginId": PLUGIN_ID, "enabled": enabled }),
                    context: None,
                    run_id: None,
                },
            )
            .unwrap()
        };
        // 开库已按 `plugins.enabled` + 准入自动激活。
        assert!(state.plugin_host().is_active(PLUGIN_ID));
        assert!(run(&state).is_ok());
        // 停用撤回活动实例：命令从清单消失、执行回到 INVALID_COMMAND。
        set_enabled(&state, false);
        assert!(!state.plugin_host().is_active(PLUGIN_ID));
        assert!(plugin_command_descriptors(&state).is_empty());
        assert_eq!(run(&state).unwrap_err().code, "INVALID_COMMAND");
        // 即便实例仍在活动（早于禁用生效的旧实例），执行前现场复核也拒绝。
        state
            .plugin_host()
            .activate(iris_plugin_host::PluginSpec {
                plugin_id: PLUGIN_ID.to_string(),
                plugin_root: plugin_dir.clone(),
                entry: plugin_dir.join("entry.js"),
                contributions: iris_plugin_host::ContributionSet {
                    commands: vec!["com.example.plugin.hello".into()],
                    ..Default::default()
                },
            })
            .unwrap();
        let err = run(&state).unwrap_err();
        assert_eq!(err.code, "PLUGIN_ACCESS_DENIED");
        assert_eq!(err.details.unwrap()["reason"], "plugin_disabled");
        // manifest 失效同样使命令不可执行（与网关同一条准入路径）。
        std::fs::write(plugin_dir.join("manifest.json"), "{ not json").unwrap();
        set_enabled(&state, true);
        // 准入失败只告警、不激活；旧的坏实例仍在，但复核把它挡在 not_admitted。
        let err = run(&state).unwrap_err();
        assert_eq!(err.details.unwrap()["reason"], "not_admitted");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn plugin_commands_join_the_command_list_while_loaded_and_retract_on_deactivate() {
        let root = temp_docs_vault("plugin-cmd", 1);
        plugin_fixture(&root);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();

        // 开库自动激活（按 `plugins.enabled` + 准入）：贡献已并入清单。
        assert!(
            state.plugin_host().is_active("com.example.plugin"),
            "已启用且已准入的插件应在开库后自动激活"
        );
        let descriptors = plugin_command_descriptors(&state);
        assert_eq!(descriptors.len(), 1);
        assert_eq!(descriptors[0].id, "com.example.plugin.hello");
        assert_eq!(
            descriptors[0].origin,
            iris_core::commands::CommandOrigin::Plugin
        );

        let result = execute_request(
            &state,
            CommandRequest {
                id: "com.example.plugin.hello".into(),
                params: serde_json::json!({ "x": 1 }),
                context: None,
                run_id: None,
            },
        )
        .unwrap();
        assert!(result.ok);
        assert_eq!(result.value.unwrap()["params"]["x"], 1);

        // 插件之间不能互调：其它插件以 HostApi 调这条命令被拒（不在静态公共命令面）。
        use iris_plugin_host::{HostApi, HostRequest};
        let api = KernelHostApi::new(state.session.clone());
        let err = api
            .call(HostRequest {
                plugin_id: "com.example.other".to_string(),
                method: "com.example.plugin.hello".to_string(),
                params: serde_json::json!({}),
            })
            .unwrap_err();
        assert_eq!(err.code, "INVALID_COMMAND");

        // 停用后贡献撤回：清单里消失、执行回到 INVALID_COMMAND。
        state.plugin_host().deactivate(PLUGIN_ID).unwrap();
        assert!(plugin_command_descriptors(&state).is_empty());
        let gone = execute_request(
            &state,
            CommandRequest {
                id: "com.example.plugin.hello".into(),
                params: serde_json::json!({ "x": 1 }),
                context: None,
                run_id: None,
            },
        )
        .unwrap_err();
        assert_eq!(gone.code, "INVALID_COMMAND");

        let _ = std::fs::remove_dir_all(&root);
    }

    /// 开库按 `plugins.enabled` + 准入自动激活；`pluginSetEnabled` 停用即撤回、启用即重新激活。
    #[test]
    fn plugin_enable_state_drives_runtime_activation() {
        let root = temp_docs_vault("plugin-activate", 1);
        plugin_fixture(&root);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        assert!(state.plugin_host().is_active(PLUGIN_ID));

        let set_enabled = |state: &AppState, enabled: bool| {
            execute_request(
                state,
                CommandRequest {
                    id: "app.pluginSetEnabled".into(),
                    params: serde_json::json!({ "pluginId": PLUGIN_ID, "enabled": enabled }),
                    context: None,
                    run_id: None,
                },
            )
            .unwrap()
        };
        set_enabled(&state, false);
        assert!(
            !state.plugin_host().is_active(PLUGIN_ID),
            "停用应撤掉活动实例"
        );
        assert!(plugin_command_descriptors(&state).is_empty());
        set_enabled(&state, true);
        assert!(
            state.plugin_host().is_active(PLUGIN_ID),
            "重新启用应激活插件"
        );
        assert_eq!(plugin_command_descriptors(&state).len(), 1);

        // 重新启用一个从没启用过的插件：写回注册表后同一条激活路径生效。
        let disabled_root = temp_docs_vault("plugin-enable-new", 1);
        std::fs::write(disabled_root.join("iris.yaml"), "plugins:\n  enabled: []\n").unwrap();
        let dir = disabled_root.join("plugins").join(PLUGIN_ID);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("entry.js"),
            "export function invoke() { return 1; }\n",
        )
        .unwrap();
        std::fs::write(dir.join("manifest.json"), PLUGIN_MANIFEST).unwrap();
        let state2 = AppState::default();
        execute_request(&state2, open_vault_request(&disabled_root)).unwrap();
        assert!(!state2.plugin_host().is_active(PLUGIN_ID));
        set_enabled(&state2, true);
        assert!(state2.plugin_host().is_active(PLUGIN_ID));

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&disabled_root);
    }

    /// 切库：先停用旧库的活动插件（贡献撤回），再激活新库已启用且已准入的插件。
    #[test]
    fn switching_vault_retracts_the_old_vaults_plugins() {
        let old = temp_docs_vault("plugin-switch-old", 1);
        plugin_fixture(&old);
        let new = temp_docs_vault("plugin-switch-new", 1);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&old)).unwrap();
        assert!(state.plugin_host().is_active(PLUGIN_ID));
        execute_request(&state, open_vault_request(&new)).unwrap();
        assert!(
            !state.plugin_host().is_active(PLUGIN_ID),
            "切到未启用插件的库后旧库实例必须停用"
        );
        assert!(plugin_command_descriptors(&state).is_empty());
        execute_request(&state, open_vault_request(&old)).unwrap();
        assert!(state.plugin_host().is_active(PLUGIN_ID));
        let _ = std::fs::remove_dir_all(&old);
        let _ = std::fs::remove_dir_all(&new);
    }

    /// 插件激活失败（入口语法错误）不得让开库失败；其余插件照常激活。
    #[test]
    fn plugin_activation_failure_does_not_block_vault_open() {
        let root = temp_docs_vault("plugin-bad-entry", 2);
        plugin_fixture(&root);
        std::fs::write(
            root.join("plugins").join(PLUGIN_ID).join("entry.js"),
            "export function ( broken\n",
        )
        .unwrap();
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        assert!(!state.plugin_host().is_active(PLUGIN_ID));
        assert!(plugin_command_descriptors(&state).is_empty());
        // 库仍可用。
        assert!(read_doc_request(&state, "doc0000.md").is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 安全模式：开库不激活任何插件（不加载、不执行、不贡献）。
    #[test]
    fn safe_mode_opens_the_vault_without_activating_plugins() {
        let root = temp_docs_vault("plugin-safe-mode", 1);
        plugin_fixture(&root);
        let state = AppState::default();
        state.enter_safe_mode();
        execute_request(&state, open_vault_request(&root)).unwrap();
        assert!(!state.plugin_host().is_active(PLUGIN_ID));
        assert!(plugin_command_descriptors(&state).is_empty());
        let err = execute_request(
            &state,
            CommandRequest {
                id: "com.example.plugin.hello".into(),
                params: serde_json::json!({}),
                context: None,
                run_id: None,
            },
        )
        .unwrap_err();
        assert_eq!(err.code, "INVALID_COMMAND");
        assert!(read_doc_request(&state, "doc0000.md").is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    // —— M6-8H：安全模式的两个入口 ——

    /// 「下次以安全模式启动」：挂起 / 取消经 `apply_safe_mode` 生效，启动消费是一次性的；
    /// 缺 `enabled` 与未知 action 一律 `INVALID_PARAMS`。
    #[test]
    fn next_launch_flag_round_trips_and_is_consumed_once() {
        let dir = ensure_plugin_app_data();
        // 标记是进程级共享文件：别的用例可能留下挂起状态，先归零。
        crate::safe_mode::disarm(dir).unwrap();
        let state = AppState::default();

        let armed = apply_safe_mode(&state, "nextLaunch", Some(true)).unwrap();
        assert!(armed.next_launch, "挂起后 nextLaunch 必须为真");
        assert!(!armed.active, "挂起只影响下次启动，本次会话不进安全模式");
        assert!(crate::safe_mode::is_armed(dir));

        let off = apply_safe_mode(&state, "nextLaunch", Some(false)).unwrap();
        assert!(!off.next_launch);
        assert!(!crate::safe_mode::is_armed(dir));

        assert_eq!(
            apply_safe_mode(&state, "nextLaunch", None)
                .unwrap_err()
                .code,
            "INVALID_PARAMS"
        );
        assert_eq!(
            apply_safe_mode(&state, "nope", None).unwrap_err().code,
            "INVALID_PARAMS"
        );

        // 挂起后被启动消费：进入安全模式且标记消失（一次性）。
        apply_safe_mode(&state, "nextLaunch", Some(true)).unwrap();
        assert!(crate::safe_mode::consume(dir), "挂起后启动必须进入安全模式");
        assert!(!crate::safe_mode::is_armed(dir), "消费必须删除标记");
        assert!(
            !crate::safe_mode::consume(dir),
            "第二次启动不得再次进入安全模式"
        );
    }

    /// 「立即卸载全部」：停用全部实例 + 本次会话进入安全模式 + 清空该 vault 的密钥；
    /// **不改写** `iris.yaml`、**不动**授权；随后启用也不激活，准入快照为空（不贡献）。
    #[test]
    fn unload_all_deactivates_purges_secrets_and_freezes_activation() {
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-unload-all", 1);
        plugin_fixture(&root);
        let (store, keychain) = secrets_store();
        let state = AppState::with_gateways(
            stub_net_gateway(StubNetTransport::new(vec![])),
            store.clone(),
        );
        execute_request(&state, open_vault_request(&root)).unwrap();
        assert!(state.plugin_host().is_active(PLUGIN_ID));

        // 授权与密钥各就位：授权**不得**被卸载动到，密钥必须清空。
        let grants = iris_core::plugin::grants::GrantStore::new(app_data);
        grants.grant(&root, PLUGIN_ID, Capability::FsRead).unwrap();
        let vault_id = iris_core::plugin::grants::vault_id(&root).unwrap();
        store.set(&vault_id, PLUGIN_ID, "token", "s3cret").unwrap();
        assert_eq!(keychain.len(), 1);

        let registry_before = std::fs::read_to_string(root.join("iris.yaml")).unwrap();
        let out = apply_safe_mode(&state, "unloadAll", None).unwrap();
        assert!(out.active, "卸载后本次会话必须处于安全模式");
        assert_eq!(out.purged_keys, 1);
        assert_eq!(out.purge_error, None);
        assert!(
            !state.plugin_host().is_active(PLUGIN_ID),
            "实例必须全部停用"
        );
        assert_eq!(keychain.len(), 0, "该 vault 的插件密钥必须清空");
        assert!(store.list(&vault_id, PLUGIN_ID).unwrap().is_empty());
        assert_eq!(
            std::fs::read_to_string(root.join("iris.yaml")).unwrap(),
            registry_before,
            "安全模式不得改写启用状态"
        );
        assert!(
            grants
                .granted(&root, PLUGIN_ID)
                .contains(&Capability::FsRead),
            "卸载不动授权（撤权仍是显式动作）"
        );

        // 不贡献：准入快照为空；随后启用也不激活。
        let snapshot = plugin_admission_snapshot(&state).unwrap();
        assert!(snapshot.admitted_plugin_ids.is_empty());
        assert!(snapshot.enabled_plugin_ids.is_empty());
        assert!(snapshot.renderers.is_empty() && snapshot.slots.is_empty());
        for enabled in [false, true] {
            execute_request(
                &state,
                CommandRequest {
                    id: "app.pluginSetEnabled".into(),
                    params: serde_json::json!({ "pluginId": PLUGIN_ID, "enabled": enabled }),
                    context: None,
                    run_id: None,
                },
            )
            .unwrap();
            assert!(
                !state.plugin_host().is_active(PLUGIN_ID),
                "安全模式下启用不得激活（enabled = {enabled}）"
            );
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 未开库时「立即卸载全部」仍然进入安全模式，密钥清理以 `purgeError` 显式回报。
    #[test]
    fn unload_all_without_vault_reports_purge_failure() {
        let (store, _keychain) = secrets_store();
        let state = AppState::with_gateways(stub_net_gateway(StubNetTransport::new(vec![])), store);
        let out = apply_safe_mode(&state, "unloadAll", None).unwrap();
        assert!(out.active, "未开库也必须进入安全模式");
        assert_eq!(out.purged_keys, 0);
        assert!(
            out.purge_error.is_some(),
            "未开库必须显式回报清理未执行，不得静默当成已清干净"
        );
    }

    /// 安全模式下准入快照为空（不贡献）；同一 vault 在正常模式下仍有贡献。
    #[test]
    fn admission_snapshot_is_empty_in_safe_mode() {
        let root = temp_docs_vault("plugin-safe-snapshot", 1);
        plugin_fixture(&root);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        let normal = plugin_admission_snapshot(&state).unwrap();
        assert!(normal.admitted_plugin_ids.iter().any(|id| id == PLUGIN_ID));
        state.enter_safe_mode();
        let safe = plugin_admission_snapshot(&state).unwrap();
        assert!(safe.admitted_plugin_ids.is_empty());
        assert!(safe.enabled_plugin_ids.is_empty());
        assert!(safe.grants.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    // —— M6-8G：围栏渲染器（plugin_render）——

    const RENDER_PLUGIN_ID: &str = "com.example.render";
    const RENDER_PLUGIN_MANIFEST: &str = r#"{
        "id":"com.example.render","apiVersion":1,"entry":"entry.js",
        "permissions":["editor:decorate"],
        "renderers":[
            {"id":"com.example.render.chart","info":"chart","match":"exact","caseSensitive":true,"requires":["editor:decorate"]},
            {"id":"com.example.render.bad","info":"bad","match":"exact","caseSensitive":true,"requires":["editor:decorate"]},
            {"id":"com.example.render.big","info":"big","match":"exact","caseSensitive":true,"requires":["editor:decorate"]},
            {"id":"com.example.render.nonobj","info":"nonobj","match":"exact","caseSensitive":true,"requires":["editor:decorate"]},
            {"id":"com.example.render.throw","info":"throw","match":"exact","caseSensitive":true,"requires":["editor:decorate"]},
            {"id":"com.example.render.slow","info":"slow","match":"exact","caseSensitive":true,"requires":["editor:decorate"]},
            {"id":"com.example.render.hang","info":"hang","match":"exact","caseSensitive":true,"requires":["editor:decorate"]}
        ]
    }"#;

    const RENDER_ENTRY_JS: &str = r#"
export function invoke(method, params) {
  if (method !== "render") return null;
  switch (params.rendererId) {
    case "com.example.render.chart":
      return { kind: "element", tag: "p", children: [
        { kind: "text", value: "chart:" + params.info + ":" + params.source + ":" + params.doc }
      ] };
    case "com.example.render.bad":
      return { kind: "element", tag: "script" };
    case "com.example.render.big": {
      const children = [];
      for (let i = 0; i < 65; i++) children.push({ kind: "text", value: "x" });
      return { kind: "element", tag: "p", children };
    }
    case "com.example.render.nonobj":
      return "not-an-object";
    case "com.example.render.throw":
      throw new Error("boom");
    case "com.example.render.slow": {
      const end = Date.now() + 400;
      while (Date.now() < end) {}
      return { kind: "text", value: "done" };
    }
    case "com.example.render.hang":
      while (true) {}
    default:
      return null;
  }
}
"#;

    fn render_plugin_fixture(root: &std::path::Path) {
        std::fs::write(
            root.join("iris.yaml"),
            "plugins:\n  enabled: [com.example.render]\n",
        )
        .unwrap();
        let dir = root.join("plugins").join(RENDER_PLUGIN_ID);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("entry.js"), RENDER_ENTRY_JS).unwrap();
        std::fs::write(dir.join("manifest.json"), RENDER_PLUGIN_MANIFEST).unwrap();
    }

    fn render_call(
        state: &AppState,
        renderer_id: &str,
        doc: &str,
        info: &str,
        source: &str,
    ) -> Result<Value, IpcError> {
        super::run_plugin_render(state, RENDER_PLUGIN_ID, renderer_id, doc, info, source)
    }

    #[test]
    fn plugin_render_returns_the_validated_tree() {
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-render-ok", 1);
        render_plugin_fixture(&root);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        iris_core::plugin::grants::GrantStore::new(app_data)
            .grant(&root, RENDER_PLUGIN_ID, Capability::EditorDecorate)
            .unwrap();
        let value = render_call(
            &state,
            "com.example.render.chart",
            "doc0000.md",
            "chart",
            "a,b\n1,2",
        )
        .unwrap();
        assert_eq!(value["kind"], "element");
        assert_eq!(value["tag"], "p");
        assert_eq!(
            value["children"][0]["value"],
            "chart:chart:a,b\n1,2:doc0000.md"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn plugin_render_refuses_ungranted_unknown_and_inactive() {
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-render-deny", 1);
        render_plugin_fixture(&root);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();

        // 未授权：PLUGIN_ACCESS_DENIED + capability_not_granted + details.command
        let err =
            render_call(&state, "com.example.render.chart", "d.md", "chart", "x").unwrap_err();
        assert_eq!(err.code, "PLUGIN_ACCESS_DENIED");
        let details = err.details.unwrap();
        assert_eq!(details["reason"], "capability_not_granted");
        assert_eq!(details["command"], "plugin_render");
        assert_eq!(
            details["capabilities"],
            serde_json::json!(["editor:decorate"])
        );

        iris_core::plugin::grants::GrantStore::new(app_data)
            .grant(&root, RENDER_PLUGIN_ID, Capability::EditorDecorate)
            .unwrap();

        // 渲染器不属于该插件（未注册）→ RENDER_UNAVAILABLE
        let err = render_call(&state, "com.example.render.nope", "d.md", "chart", "x").unwrap_err();
        assert_eq!(err.code, "RENDER_UNAVAILABLE");
        assert!(err.details.is_none());

        // 停用后：RENDER_UNAVAILABLE
        state.plugin_host().deactivate(RENDER_PLUGIN_ID).unwrap();
        let err =
            render_call(&state, "com.example.render.chart", "d.md", "chart", "x").unwrap_err();
        assert_eq!(err.code, "RENDER_UNAVAILABLE");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn plugin_render_maps_tree_errors_and_plugin_failures() {
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-render-err", 1);
        render_plugin_fixture(&root);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        iris_core::plugin::grants::GrantStore::new(app_data)
            .grant(&root, RENDER_PLUGIN_ID, Capability::EditorDecorate)
            .unwrap();

        // 非法树：RENDER_TREE_INVALID，details 带 path / reason。
        let err = render_call(&state, "com.example.render.bad", "d.md", "bad", "x").unwrap_err();
        assert_eq!(err.code, "RENDER_TREE_INVALID");
        let details = err.details.unwrap();
        assert_eq!(details["path"], "$");
        assert_eq!(details["reason"], "tag_not_allowed");

        // 超限（65 个子节点 > 64）：RENDER_TOO_LARGE。
        let err = render_call(&state, "com.example.render.big", "d.md", "big", "x").unwrap_err();
        assert_eq!(err.code, "RENDER_TOO_LARGE");
        let details = err.details.unwrap();
        assert_eq!(details["reason"], "too_many_children");

        // 返回值不是 JSON 对象：RENDER_ERROR（不是树校验错）。
        let err =
            render_call(&state, "com.example.render.nonobj", "d.md", "nonobj", "x").unwrap_err();
        assert_eq!(err.code, "RENDER_ERROR");
        assert!(err.details.is_none());

        // 插件抛错：RENDER_ERROR。
        let err =
            render_call(&state, "com.example.render.throw", "d.md", "throw", "x").unwrap_err();
        assert_eq!(err.code, "RENDER_ERROR");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn plugin_render_times_out_and_busy_gate_is_per_plugin() {
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-render-gate", 1);
        render_plugin_fixture(&root);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        iris_core::plugin::grants::GrantStore::new(app_data)
            .grant(&root, RENDER_PLUGIN_ID, Capability::EditorDecorate)
            .unwrap();

        // 并发闸：先占用 2 个名额（slow 渲染器 400 ms），第 3 个立刻 RENDER_BUSY、不排队。
        let state1 = state.clone();
        let a = std::thread::spawn(move || {
            render_call(&state1, "com.example.render.slow", "d.md", "slow", "x")
        });
        let state2 = state.clone();
        let b = std::thread::spawn(move || {
            render_call(&state2, "com.example.render.slow", "d.md", "slow", "y")
        });
        // 等到两个名额都占上（渲染闸在 invoke 之前获取）。
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        loop {
            let n = state
                .render_gate
                .counts
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(RENDER_PLUGIN_ID)
                .copied()
                .unwrap_or(0);
            if n == 2 {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "两个渲染名额应已占用");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let err = render_call(&state, "com.example.render.slow", "d.md", "slow", "z").unwrap_err();
        assert_eq!(err.code, "RENDER_BUSY");
        a.join().unwrap().unwrap();
        b.join().unwrap().unwrap();
        // 名额已释放：再来一次可成功。
        let out = render_call(&state, "com.example.render.slow", "d.md", "slow", "w").unwrap();
        assert!(out.is_object());

        // 3 s 超时：同步死循环也被打断 → RENDER_TIMEOUT。
        let started = std::time::Instant::now();
        let err = render_call(&state, "com.example.render.hang", "d.md", "hang", "x").unwrap_err();
        assert_eq!(err.code, "RENDER_TIMEOUT");
        assert!(
            started.elapsed() >= std::time::Duration::from_secs(2),
            "超时不应立即返回：{:?}",
            started.elapsed()
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn plugin_revoke_cancels_an_in_flight_render() {
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-render-revoke", 1);
        render_plugin_fixture(&root);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        iris_core::plugin::grants::GrantStore::new(app_data)
            .grant(&root, RENDER_PLUGIN_ID, Capability::EditorDecorate)
            .unwrap();

        let state1 = state.clone();
        let worker = std::thread::spawn(move || {
            render_call(&state1, "com.example.render.hang", "d.md", "hang", "x")
        });
        // 等到渲染已长时间在插件线程里执行（而不是还没开始）。
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        loop {
            let n = state
                .render_gate
                .counts
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(RENDER_PLUGIN_ID)
                .copied()
                .unwrap_or(0);
            if n == 1 {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "渲染应已占名额");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
        execute_request(
            &state,
            CommandRequest {
                id: "app.pluginRevoke".into(),
                params: serde_json::json!({
                    "pluginId": RENDER_PLUGIN_ID,
                    "capability": "editor:decorate",
                }),
                context: None,
                run_id: None,
            },
        )
        .unwrap();
        let started = std::time::Instant::now();
        let err = worker.join().unwrap().unwrap_err();
        assert_eq!(err.code, "CANCELLED");
        assert!(
            started.elapsed() < std::time::Duration::from_secs(2),
            "撤权应立刻打断在途渲染"
        );
        // 插件仍在运行（撤权不拆运行时），重新授权后可继续渲染。
        assert!(state.plugin_host().is_active(RENDER_PLUGIN_ID));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 插件长任务与宿主共用 `RunRegistry`：`runId` 可见于事件、`command_cancel` 可取消，
    /// 终态 `CANCELLED` 且提交点前零副作用。
    #[test]
    fn plugin_long_task_is_registered_and_cancelable_by_run_id() {
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-cancel-run", 1);
        plugin_fixture(&root);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        let store = iris_core::plugin::grants::GrantStore::new(app_data);
        for cap in [Capability::FsRead, Capability::FsWrite] {
            store.grant(&root, PLUGIN_ID, cap).unwrap();
        }
        let api = state.host_api().clone();
        let dest_dir = std::env::temp_dir().join(format!(
            "iris-plugin-cancel-run-dest-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dest_dir).unwrap();
        let dest = dest_dir.join("out.docx");
        let dest_string = dest.to_string_lossy().to_string();
        let worker = std::thread::spawn(move || {
            use iris_plugin_host::{HostApi, HostRequest};
            api.call(HostRequest {
                plugin_id: PLUGIN_ID.to_string(),
                method: "export.docx".to_string(),
                params: serde_json::json!({ "doc": "doc0000.md", "dest": dest_string }),
            })
        });
        // 等到任务已登记在 `RunRegistry`（登记发生在任何副作用之前）。
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let run_id = loop {
            let active = state
                .runs
                .active
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .keys()
                .next()
                .cloned();
            if let Some(id) = active {
                break id;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "插件长任务应已登记运行"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        let accepted = state.runs.cancel(&run_id);
        assert!(accepted.accepted, "runId 应可取消：{accepted:?}");
        assert_eq!(accepted.reason, "cancelling");
        let err = worker.join().unwrap().unwrap_err();
        assert_eq!(err.code, "CANCELLED", "runId 取消应抢占插件长任务：{err:?}");
        assert!(!dest.exists(), "提交点前被取消不得落导出目标");
        // 终态后登记已注销（runId 可复用）。
        assert!(
            !state
                .runs
                .active
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .contains_key(&run_id)
        );

        let _ = std::fs::remove_dir_all(&dest_dir);
        let _ = std::fs::remove_dir_all(&root);
    }

    // —— M6-8G：插槽激活（plugin_slot_activate）——

    const SLOT_PLUGIN_ID: &str = "com.example.slot";
    const SLOT_PLUGIN_MANIFEST: &str = r#"{
        "id":"com.example.slot","apiVersion":1,"entry":"entry.js",
        "permissions":["ui:slot"],
        "slots":[
            {"contributionId":"com.example.slot.one","slot":"statusbar","label":"项一","icon":"gear"},
            {"contributionId":"com.example.slot.two","slot":"statusbar","label":"项二"},
            {"contributionId":"com.example.slot.throw","slot":"statusbar","label":"抛错"},
            {"contributionId":"com.example.slot.hang","slot":"statusbar","label":"挂死"}
        ]
    }"#;

    const SLOT_ENTRY_JS: &str = r#"
export function invoke(method, params) {
  if (method !== "slot.activate") return null;
  switch (params.contributionId) {
    case "com.example.slot.one": return { clicked: "one" };
    case "com.example.slot.two": return null;
    case "com.example.slot.throw": throw new Error("slot boom");
    case "com.example.slot.hang": while (true) {}
    default: return null;
  }
}
"#;

    fn slot_plugin_fixture(root: &std::path::Path) {
        std::fs::write(
            root.join("iris.yaml"),
            "plugins:\n  enabled: [com.example.slot]\n",
        )
        .unwrap();
        let dir = root.join("plugins").join(SLOT_PLUGIN_ID);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("entry.js"), SLOT_ENTRY_JS).unwrap();
        std::fs::write(dir.join("manifest.json"), SLOT_PLUGIN_MANIFEST).unwrap();
    }

    fn slot_call(state: &AppState, contribution_id: &str) -> Result<Value, IpcError> {
        super::run_plugin_slot_activate(state, SLOT_PLUGIN_ID, contribution_id)
    }

    #[test]
    fn plugin_slot_activate_calls_the_plugin_and_returns_null() {
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-slot-ok", 1);
        slot_plugin_fixture(&root);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        iris_core::plugin::grants::GrantStore::new(app_data)
            .grant(&root, SLOT_PLUGIN_ID, Capability::UiSlot)
            .unwrap();
        let out = slot_call(&state, "com.example.slot.one").unwrap();
        assert_eq!(out, Value::Null, "成功一律返回 null（插件返回值不外泄）");
        // 点击不写 vault：文档哈希 / mtime 不变。
        let before = read_doc_request(&state, "doc0000.md").unwrap();
        slot_call(&state, "com.example.slot.two").unwrap();
        let after = read_doc_request(&state, "doc0000.md").unwrap();
        assert_eq!(before.hash, after.hash);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn plugin_slot_activate_denies_missing_grant_and_foreign_contribution() {
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-slot-deny", 1);
        slot_plugin_fixture(&root);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        // 未授权 ui:slot → PLUGIN_ACCESS_DENIED（reason=capability_not_granted）。
        let err = slot_call(&state, "com.example.slot.one").unwrap_err();
        assert_eq!(err.code, "PLUGIN_ACCESS_DENIED");
        assert_eq!(
            err.details.as_ref().unwrap()["command"],
            "plugin_slot_activate"
        );
        assert_eq!(
            err.details.as_ref().unwrap()["reason"],
            "capability_not_granted"
        );

        iris_core::plugin::grants::GrantStore::new(app_data)
            .grant(&root, SLOT_PLUGIN_ID, Capability::UiSlot)
            .unwrap();
        // 不属于该插件的贡献 → SLOT_UNAVAILABLE。
        let err = slot_call(&state, "com.example.slot.nope").unwrap_err();
        assert_eq!(err.code, "SLOT_UNAVAILABLE");
        let err = slot_call(&state, "com.example.other.x").unwrap_err();
        assert_eq!(err.code, "SLOT_UNAVAILABLE");
        // 未激活的插件 → SLOT_UNAVAILABLE。
        state.plugin_host().deactivate(SLOT_PLUGIN_ID).unwrap();
        let err = slot_call(&state, "com.example.slot.one").unwrap_err();
        assert_eq!(err.code, "SLOT_UNAVAILABLE");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn plugin_slot_activate_maps_plugin_error_and_timeout() {
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-slot-err", 1);
        slot_plugin_fixture(&root);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        iris_core::plugin::grants::GrantStore::new(app_data)
            .grant(&root, SLOT_PLUGIN_ID, Capability::UiSlot)
            .unwrap();
        let err = slot_call(&state, "com.example.slot.throw").unwrap_err();
        assert_eq!(err.code, "SLOT_ACTIVATE_ERROR");
        assert!(err.message.contains("slot boom"), "{}", err.message);

        let started = std::time::Instant::now();
        let err = slot_call(&state, "com.example.slot.hang").unwrap_err();
        assert_eq!(err.code, "SLOT_ACTIVATE_TIMEOUT");
        assert!(
            started.elapsed() >= std::time::Duration::from_secs(4),
            "5 s 超时不应提前返回：{:?}",
            started.elapsed()
        );
        // 超时后插件仍可服务（只打断这一次 invoke）。
        assert!(state.plugin_host().is_active(SLOT_PLUGIN_ID));
        let out = slot_call(&state, "com.example.slot.two").unwrap();
        assert_eq!(out, Value::Null);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn event_bridge_fans_out_to_subscribed_plugin_mailbox_only() {
        // 事件桥把内核事件也投给插件邮箱（只入队，不执行插件代码）。这里验证
        // 订阅的插件能在下一次 invoke 看到合并后的事件、未订阅的事件不触发。
        let root = temp_docs_vault("plugin-event-fanout", 1);
        std::fs::write(
            root.join("iris.yaml"),
            "plugins:\n  enabled: [com.example.sub]\n",
        )
        .unwrap();
        let dir = root.join("plugins").join("com.example.sub");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("manifest.json"),
            r#"{"id":"com.example.sub","apiVersion":1,"entry":"entry.js","events":["index.ready"]}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("entry.js"),
            r#"
let last = null;
let n = 0;
let first = true;
export function activate() {
  iris.on("index.ready", (e) => {
    // 首个回调忙等 400ms（< 1s 回调期限）：测试在这段窗口内再发两条事件，
    // 它们才会真的在邮箱里合并。否则两次同步 emit_event 之间插件线程可能
    // 已经把第一条排空，是否合并取决于调度（旧断言偶发 n=2）。
    if (first) {
      first = false;
      const end = Date.now() + 400;
      while (Date.now() < end) {}
    }
    last = e;
    n += 1;
  });
}
export function invoke(method) { if (method === "seen") return { last, n }; return null; }
"#,
        )
        .unwrap();
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        assert!(state.plugin_host().is_active("com.example.sub"));
        // 只走邮箱（不经过 Tauri 事件桥的 app handle）：直接广播一条内核事件。
        state.plugin_host().emit_event(
            "index.ready",
            &serde_json::json!({ "docs": 1, "blocks": 2, "runId": "run-1" }),
        );
        // 等插件线程进入首个回调的忙等窗口，再发两条：确定性验证同一事件名合并。
        std::thread::sleep(std::time::Duration::from_millis(80));
        state.plugin_host().emit_event(
            "index.ready",
            &serde_json::json!({ "docs": 1, "blocks": 2, "runId": "run-2" }),
        );
        state.plugin_host().emit_event(
            "index.ready",
            &serde_json::json!({ "docs": 1, "blocks": 2, "runId": "run-3" }),
        );
        let seen = state
            .plugin_host()
            .invoke("com.example.sub", "seen", Value::Null)
            .unwrap();
        assert_eq!(
            seen["n"], 2,
            "首条已投递 + 忙等窗口内两条合并为一条：{seen:?}"
        );
        assert_eq!(seen["last"]["payload"]["runId"], "run-3", "合并取最新载荷");
        assert_eq!(seen["last"]["coalesced"], 1, "被并入的旧事件数：{seen:?}");
        // 未订阅的事件不会进邮箱 / 不调用 handler。
        state.plugin_host().emit_event(
            "doc.changed",
            &serde_json::json!({"relPath":"a.md","change":"modified"}),
        );
        let again = state
            .plugin_host()
            .invoke("com.example.sub", "seen", Value::Null)
            .unwrap();
        assert_eq!(again["n"], 2);
        // `attach_event_bridge` 需要 AppHandle，单测里不挂 Tauri；广播入口的形状已由上面
        // 的 `emit_event` 走过（映射在桥里，Tauri 事件 payload 与 docs 事件表由 28b 对拍）。
        state.plugin_host().deactivate_all();
        let _ = std::fs::remove_dir_all(&root);
    }

    // —— M6-8H：真实 fixture 插件端到端（命令 / 网关 / 渲染器 / 插槽 / 事件 / 生命周期）——

    const E2E_PLUGIN_ID: &str = "com.example.e2e";
    const E2E_MANIFEST: &str = r#"{
        "id":"com.example.e2e","apiVersion":1,"entry":"entry.js",
        "permissions":["fs-read","editor:decorate","ui:slot"],
        "commands":[{"id":"com.example.e2e.hello"}],
        "renderers":[{"id":"com.example.e2e.chart","info":"chart","match":"exact","caseSensitive":true,"requires":["editor:decorate"]}],
        "slots":[{"contributionId":"com.example.e2e.status","slot":"statusbar","label":"E2E"}],
        "events":["index.ready"]
    }"#;
    const E2E_ENTRY_JS: &str = r#"
let seen = null;
export function activate() { iris.on("index.ready", (e) => { seen = e; }); }
export async function invoke(method, params) {
  switch (method) {
    case "render":
      return { kind: "element", tag: "p", attrs: {}, children: [{ kind: "text", value: "chart:" + params.source }] };
    case "slot.activate":
      return null;
    case "com.example.e2e.hello": {
      // 经能力网关读一份文档：未授权拿到结构化拒绝，授权后拿到正文；顺带回带事件邮箱的观察值。
      try {
        const read = await iris.call("fs.read", { path: "doc0000.md" });
        return { ok: true, via: "gateway", bytes: read.text.length, seen: seen === null ? null : seen.payload.runId };
      } catch (e) {
        return { ok: false, code: e.code, reason: e.reason ?? null, seen: seen === null ? null : seen.payload.runId };
      }
    }
    default:
      return null;
  }
}
"#;

    fn e2e_plugin_fixture(root: &std::path::Path) {
        std::fs::write(
            root.join("iris.yaml"),
            "plugins:\n  enabled: [com.example.e2e]\n",
        )
        .unwrap();
        let dir = root.join("plugins").join(E2E_PLUGIN_ID);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("manifest.json"), E2E_MANIFEST).unwrap();
        std::fs::write(dir.join("entry.js"), E2E_ENTRY_JS).unwrap();
    }

    /// 一个 fixture 插件把 M6-8 的六个面串起来：开库自动激活 → 插件命令进清单并可执行 →
    /// 网关现场准入（授权 / 撤权即时生效）→ 渲染器（`requires` 全部授权 + 树校验）→
    /// 插槽（`ui:slot`）→ 事件邮箱 → 停用撤回贡献。
    #[test]
    fn fixture_plugin_end_to_end_covers_every_surface() {
        let app_data = ensure_plugin_app_data();
        let root = temp_docs_vault("plugin-e2e", 1);
        e2e_plugin_fixture(&root);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        // ① 开库按 `plugins.enabled` + 准入自动激活。
        assert!(state.plugin_host().is_active(E2E_PLUGIN_ID));

        let run_hello = |state: &AppState| {
            execute_request(
                state,
                CommandRequest {
                    id: "com.example.e2e.hello".into(),
                    params: serde_json::json!({}),
                    context: None,
                    run_id: None,
                },
            )
            .unwrap()
            .value
            .unwrap()
        };
        let value = |state: &AppState| run_hello(state);

        // ② 插件命令进命令清单；未授权时网关给结构化拒绝（插件侧拿到 reason）。
        assert!(
            plugin_command_descriptors(&state)
                .iter()
                .any(|d| d.id == "com.example.e2e.hello")
        );
        let denied = value(&state);
        assert_eq!(denied["ok"], serde_json::json!(false));
        assert_eq!(denied["code"], serde_json::json!("PLUGIN_ACCESS_DENIED"));
        assert_eq!(
            denied["reason"],
            serde_json::json!("capability_not_granted")
        );

        // ③ 授权后放行；撤权在下一次网关调用前生效。
        let store = iris_core::plugin::grants::GrantStore::new(app_data);
        store
            .grant(&root, E2E_PLUGIN_ID, Capability::FsRead)
            .unwrap();
        let allowed = value(&state);
        assert_eq!(allowed["ok"], serde_json::json!(true), "{allowed:?}");
        assert_eq!(allowed["via"], serde_json::json!("gateway"));
        assert!(allowed["bytes"].as_u64().unwrap() > 0);
        store
            .revoke(&root, E2E_PLUGIN_ID, Capability::FsRead)
            .unwrap();
        assert_eq!(
            value(&state)["reason"],
            serde_json::json!("capability_not_granted"),
            "撤权必须在下一次网关调用前生效"
        );

        // ④ 渲染器：`requires` 未全部授权 → 拒绝；授权后返回通过校验的声明式树。
        let render = |state: &AppState| {
            super::run_plugin_render(
                state,
                E2E_PLUGIN_ID,
                "com.example.e2e.chart",
                "doc0000.md",
                "chart",
                "A --> B",
            )
        };
        assert_eq!(render(&state).unwrap_err().code, "PLUGIN_ACCESS_DENIED");
        store
            .grant(&root, E2E_PLUGIN_ID, Capability::EditorDecorate)
            .unwrap();
        let tree = render(&state).unwrap();
        assert_eq!(tree["tag"], serde_json::json!("p"));
        assert_eq!(
            tree["children"][0]["value"],
            serde_json::json!("chart:A --> B")
        );

        // ⑤ 插槽：未授 `ui:slot` 拒绝；授权后激活成功返回 null，且不写 vault。
        let slot = |state: &AppState| {
            super::run_plugin_slot_activate(state, E2E_PLUGIN_ID, "com.example.e2e.status")
        };
        assert_eq!(slot(&state).unwrap_err().code, "PLUGIN_ACCESS_DENIED");
        store
            .grant(&root, E2E_PLUGIN_ID, Capability::UiSlot)
            .unwrap();
        let before = read_doc_request(&state, "doc0000.md").unwrap();
        assert_eq!(slot(&state).unwrap(), Value::Null);
        assert_eq!(
            read_doc_request(&state, "doc0000.md").unwrap().hash,
            before.hash
        );

        // ⑥ 事件：订阅的 `index.ready` 进邮箱并被插件 handler 看到；未订阅的事件不投递。
        state.plugin_host().emit_event(
            "index.ready",
            &serde_json::json!({ "docs": 1, "blocks": 2, "runId": "run-e2e" }),
        );
        state
            .plugin_host()
            .emit_event("doc.changed", &serde_json::json!({ "relPath": "a.md" }));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while state
            .plugin_host()
            .event_stats(E2E_PLUGIN_ID)
            .map(|s| s.delivered)
            .unwrap_or(0)
            == 0
        {
            assert!(
                std::time::Instant::now() < deadline,
                "订阅的事件应在 5 s 内投递到插件"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(value(&state)["seen"], serde_json::json!("run-e2e"));

        // ⑦ 停用撤回贡献：命令从清单消失、执行回 `INVALID_COMMAND`，渲染 / 插槽现场拒绝。
        execute_request(
            &state,
            CommandRequest {
                id: "app.pluginSetEnabled".into(),
                params: serde_json::json!({ "pluginId": E2E_PLUGIN_ID, "enabled": false }),
                context: None,
                run_id: None,
            },
        )
        .unwrap();
        assert!(!state.plugin_host().is_active(E2E_PLUGIN_ID));
        assert!(plugin_command_descriptors(&state).is_empty());
        assert_eq!(
            execute_request(
                &state,
                CommandRequest {
                    id: "com.example.e2e.hello".into(),
                    params: serde_json::json!({}),
                    context: None,
                    run_id: None,
                },
            )
            .unwrap_err()
            .code,
            "INVALID_COMMAND"
        );
        assert_eq!(render(&state).unwrap_err().code, "PLUGIN_ACCESS_DENIED");
        assert_eq!(slot(&state).unwrap_err().code, "PLUGIN_ACCESS_DENIED");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 零插件可完整运行（M6-8H 验收）：没有 `plugins/` 的 vault 照常开库、读文档、跑内建命令；
    /// 插件入口对不存在的插件一律结构化拒绝，不影响宿主。
    #[test]
    fn zero_plugin_vault_is_fully_usable() {
        let root = temp_docs_vault("zero-plugin", 2);
        let state = AppState::default();
        execute_request(&state, open_vault_request(&root)).unwrap();
        assert!(read_doc_request(&state, "doc0000.md").is_ok());
        assert!(plugin_command_descriptors(&state).is_empty());
        let snapshot = plugin_admission_snapshot(&state).unwrap();
        assert!(snapshot.enabled_plugin_ids.is_empty());
        assert!(snapshot.admitted_plugin_ids.is_empty());
        assert!(snapshot.grants.is_empty());
        assert!(snapshot.renderers.is_empty() && snapshot.slots.is_empty());
        let listed = execute_request(
            &state,
            CommandRequest {
                id: "app.pluginList".into(),
                params: serde_json::json!({}),
                context: None,
                run_id: None,
            },
        )
        .unwrap();
        assert_eq!(listed.value, Some(serde_json::json!([])));
        assert_eq!(
            super::run_plugin_render(
                &state,
                "com.example.none",
                "com.example.none.chart",
                "doc0000.md",
                "chart",
                "A --> B",
            )
            .unwrap_err()
            .code,
            "PLUGIN_ACCESS_DENIED"
        );
        assert_eq!(
            super::run_plugin_slot_activate(&state, "com.example.none", "com.example.none.status")
                .unwrap_err()
                .code,
            "PLUGIN_ACCESS_DENIED"
        );
        // 内建命令照常执行。
        let about = execute_request(
            &state,
            CommandRequest {
                id: "app.about".into(),
                params: serde_json::json!({}),
                context: None,
                run_id: None,
            },
        )
        .unwrap();
        assert!(about.value.is_some());
        let _ = std::fs::remove_dir_all(&root);
    }
}
