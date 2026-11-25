//! Iris 文本内核：由文件推导结构的无头逻辑。
//!
//! 约束（spec I4/I5）：无 UI 依赖、无网络；本 crate 不读写文件系统（S1 起由 fs 模块负责）。

pub mod commands;
pub mod error;
pub mod model;
