//! Iris 插件宿主（M6-8C）：**每插件一线程一运行时**的 QuickJS 运行时与异步宿主桥。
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
//! - 全局 `iris` 对象：`iris.pluginId`、`iris.call(method, params) -> Promise`。

mod bridge;
mod loader;
mod runtime;

pub use bridge::{DenyAllHostApi, HostApi, HostCallError, HostRequest};
pub use runtime::{
    ContributionSet, DEFAULT_ACTIVATE_TIMEOUT, DEFAULT_CALL_TIMEOUT, PluginHost,
    PluginRuntimeError, PluginSpec,
};

/// 插件 API 版本：与 manifest 的 `apiVersion` 字段对应，恒为 1（M6-8B 校验）。
pub const API_VERSION: u32 = 1;

#[cfg(test)]
mod tests {
    use super::API_VERSION;

    #[test]
    fn api_version_is_pinned_to_one() {
        assert_eq!(API_VERSION, 1);
    }
}
