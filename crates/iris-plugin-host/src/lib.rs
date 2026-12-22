//! 插件宿主（M6-8A 骨架）。
//!
//! 本 crate 现阶段只有骨架：**不含运行时、不含网络客户端、不依赖 `iris-core`**。
//! 运行时（QuickJS，`rquickjs =0.15.0`）在 M6-8C 落地，网络与 secure-storage 网关在
//! M6-8F 落地；契约条款见 `docs/plugins.md`，选型与 crate 边界见 ADR-0059。
//!
//! 边界纪律：`iris-core` 不得依赖本 crate；网络客户端依赖只允许出现在本 crate 的
//! 能力网关内；本 crate 不得出现 `.iris` 路径字面量（boundaries R9）。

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
