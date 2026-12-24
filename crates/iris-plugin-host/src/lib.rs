//! Iris 插件宿主（M6-8C 运行时；M6-8D 复核补齐期限打断、在途上限、取消钩子）：
//! **每插件一线程一运行时**的 QuickJS 运行时与异步宿主桥。
//!
//! 契约见 `docs/plugins.md` §7；选型与 crate 边界见 ADR-0059：
//! - 运行时用 `rquickjs =0.15.0`（`loader` + `parallel` 特性）；每插件独立线程、独立运行时。
//! - 宿主 API 全异步、带超时：插件侧 `iris.call(method, params)` 返回 Promise，真正的宿主
//!   实现 [`HostApi`] 在独立线程执行；插件入口不阻塞内核与 UI。
//! - 激活 / 停用是显式生命周期；停用撤回贡献、取消在途调用、join 线程、回收运行时。
//! - 插件不能直接触文件系统 / 网络 / 密钥库 / Tauri：只能经 [`HostApi`] 这一条缝。
//! - 边界纪律：`iris-core` 不得依赖本 crate；本 crate 不出现 `.iris` 路径字面量（R9）。
//!
//! 入口模块（`manifest.json` 的 `entry`）是一个 ES 模块：
//! - 只允许插件目录内的**相对导入**（`./`、`../`）；裸模块名 / `node:` / URL 一律拒绝；
//! - 可选导出 `activate(iris)`：激活时调用一次，可返回 Promise；
//! - 可选导出 `deactivate()`：停用时调用（尽力而为）；
//! - 可选导出 `invoke(method, params)`：宿主 `PluginHost::invoke` 调它，可返回 Promise；
//! - 全局 `iris` 对象：`iris.pluginId`、`iris.call(method, params) -> Promise`、
//!   `iris.on(eventName, handler)`（M6-8G）。
//! - 事件：宿主把内核事件按 manifest 订阅投进每插件的**有界合并邮箱**（按事件名留一条
//!   「最新 + 合并计数」），插件线程异步唤醒投递，不阻塞内核（`docs/plugins.md` §6）。

mod bridge;
mod loader;
pub mod net;
mod render_tree;
mod runtime;

pub use bridge::{DenyAllHostApi, HostApi, HostCallError, HostRequest};
pub use net::{NetContext, NetGateway};
pub use render_tree::{RenderNode, TreeError, TreeErrorKind, validate_tree};
pub use runtime::{
    ContributionSet, DEFAULT_ACTIVATE_TIMEOUT, DEFAULT_CALL_TIMEOUT, EventStats,
    MAX_IN_FLIGHT_HOST_CALLS, PluginHost, PluginRuntimeError, PluginSpec,
};
