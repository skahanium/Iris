//! 语法层：注册表（`registry`）+ 语法模型（`model`）+ 识别构建（`build`，自 v0.12.0 S3 起）。
//!
//! 单一来源规则（spec §2.7.2 / I10–I13）：
//! - 构造与三形态元数据只在 `registry::ALL` 定义；
//! - 内核与编辑器各自从同一注册表派生识别分支；
//! - 识别结果统一为 `model::SyntaxModel`，跨侧坐标用 UTF-16 半开区间。

pub mod build;
pub mod iris;
pub mod model;
pub mod registry;

pub use model::{
    Align, AutolinkKind, ConstructPayload, ConstructSpan, CrossrefKind, Diagnostic, FootnoteKind,
    IdPlacement, MaskKind, MaskRange, Severity, SyntaxModel,
};
pub use registry::{
    ALL, ConstructDef, ConstructId, DegradePolicy, ExportPolicy, RenderPolicy, WritePolicy,
};
