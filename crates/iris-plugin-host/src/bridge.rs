//! 宿主 API 桥（M6-8C）：插件 → 宿主调用的传输层。
//!
//! 契约（`docs/plugins.md` §7）：宿主 API **全异步、带超时**；插件入口不得阻塞内核与 UI。
//! 本模块只定义**传输**：`HostApi` 是由宿主实现的执行端，由调用方注入——公共命令的内核
//! 执行端在 M6-8D 落地（`src-tauri` 的 `KernelHostApi`），fs 网关（M6-8E）与
//! network / secure-storage 网关（M6-8F）后续接入同一条缝。本 crate 自身不实现任何能力。

use serde_json::Value;

/// 一次插件 → 宿主的调用请求。
#[derive(Debug, Clone, PartialEq)]
pub struct HostRequest {
    pub plugin_id: String,
    /// 宿主 API 的方法名（M6-8E 起形如 `fs.read`；08C 只传输）。
    pub method: String,
    pub params: Value,
}

/// 宿主 API 错误：结构化，插件侧以 `Error.code` / `Error.reason` / `Error.details` 可见。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HostCallError {
    pub code: String,
    pub message: String,
    /// 结构化拒绝原因（M6-8D）：取契约 §2 的固定词表
    /// （`plugin_disabled` / `not_admitted` / `command_not_public` / `command_not_exposed` /
    /// `capability_not_granted`）；非准入拒绝类错误为 `None`。
    pub reason: Option<String>,
    /// 结构化附带信息（M6-8D）：如 `capability_not_granted` 缺失的 `capabilities`。
    pub details: Option<serde_json::Value>,
}

impl HostCallError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            reason: None,
            details: None,
        }
    }

    /// 准入拒绝：`code` 固定为 `PLUGIN_ACCESS_DENIED`，`reason` 取自契约 §2 词表。
    pub fn denied(
        reason: impl Into<String>,
        message: impl Into<String>,
        details: Option<serde_json::Value>,
    ) -> Self {
        let mut err = Self::new("PLUGIN_ACCESS_DENIED", message).with_reason(reason);
        err.details = details;
        err
    }

    pub fn with_reason(mut self, reason: impl Into<String>) -> Self {
        self.reason = Some(reason.into());
        self
    }

    pub fn with_details(mut self, details: serde_json::Value) -> Self {
        self.details = Some(details);
        self
    }

    /// 宿主没实现这个方法。
    pub fn not_implemented(method: &str) -> Self {
        Self::new("NOT_IMPLEMENTED", format!("宿主 API 未实现：{method}"))
    }
}

impl std::fmt::Display for HostCallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

/// 宿主 API 的执行端。
///
/// 实现约束：
/// - 会在**独立线程**上被调用（不是插件线程、不是内核/UI 线程），可以阻塞；
/// - 不得在持 session 锁的情况下同步等待插件（那会把内核和 UI 一起堵住）；
/// - 超时 / 取消由运行时侧统一裁决：宿主调用返回得太晚，其结果被丢弃。
pub trait HostApi: Send + Sync + 'static {
    fn call(&self, request: HostRequest) -> Result<Value, HostCallError>;

    /// 该方法一次调用的响应期限（M6-8D）。
    ///
    /// 缺省 `None` → 用 `PluginHost` 的 `call_timeout`（默认 10s）。长任务（如导出）
    /// 用宿主为该命令维护的执行预算，而不是通用超时。
    fn timeout_for(&self, _method: &str) -> Option<std::time::Duration> {
        None
    }

    /// 取消该插件**全部在途宿主调用**中尚未提交的部分（M6-8D 复核补齐）。
    ///
    /// 契约 §2 / §7：撤权、禁用与停用都要「取消在途运行」。`PluginHost::deactivate` 会
    /// 调用它；撤权 / 禁用（不停用插件）由宿主直接在执行端上调用。执行端应让在途的
    /// 长任务在下一个检查点以 `CANCELLED` 结束（提交点前零副作用）。
    /// 缺省不做任何事（执行端没有可取消的在途工作时无需实现）。
    fn cancel_plugin(&self, _plugin_id: &str) {}
}

/// 默认的宿主 API：**全部拒绝**——没有任何真实能力时注入它（测试与骨架的缺省值）。
#[derive(Debug, Default, Clone, Copy)]
pub struct DenyAllHostApi;

impl HostApi for DenyAllHostApi {
    fn call(&self, request: HostRequest) -> Result<Value, HostCallError> {
        Err(HostCallError::not_implemented(&request.method))
    }
}
