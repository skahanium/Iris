//! 宿主 API 桥（M6-8C）：插件 → 宿主调用的传输层。
//!
//! 契约（`docs/plugins.md` §7）：宿主 API **全异步、带超时**；插件入口不得阻塞内核与 UI。
//! 本模块只定义**传输**：`HostApi` 是由宿主实现的执行端——真实能力网关（fs 于 M6-8E、
//! network / secure-storage 于 M6-8F、公共命令于 M6-8D）在后续阶段实现它。
//!
//! 08C 不实现任何真实能力：调用一律经过 [`HostApi`] 这一条缝，由调用方注入。

use serde_json::Value;

/// 一次插件 → 宿主的调用请求。
#[derive(Debug, Clone, PartialEq)]
pub struct HostRequest {
    pub plugin_id: String,
    /// 宿主 API 的方法名（M6-8E 起形如 `fs.read`；08C 只传输）。
    pub method: String,
    pub params: Value,
}

/// 宿主 API 错误：结构化（code + message），插件侧以 `Error.code` 可见。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HostCallError {
    pub code: String,
    pub message: String,
}

impl HostCallError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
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
}

/// 默认的宿主 API：**全部拒绝**（本阶段没有任何真实能力网关）。
/// 08D / 08E / 08F 会用真实实现替换它。
#[derive(Debug, Default, Clone, Copy)]
pub struct DenyAllHostApi;

impl HostApi for DenyAllHostApi {
    fn call(&self, request: HostRequest) -> Result<Value, HostCallError> {
        Err(HostCallError::not_implemented(&request.method))
    }
}
