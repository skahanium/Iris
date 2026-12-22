//! Iris 文本内核：由文件推导结构的无头逻辑。
//!
//! 约束（spec I4/I5）：无 UI 依赖、无网络。
//! S1 起包含 vault 读取（`path` / `vault`）；S2 起包含写入闸门（`write`）。

pub mod commands;
pub mod coord;
pub mod error;
pub mod event;
pub mod export;
pub mod index;
pub mod model;
pub mod parser;
pub mod path;
pub mod plugin;
pub mod properties;
pub mod rename;
pub mod resolver;
pub mod run;
pub mod search;
pub mod session;
pub mod syntax;
pub mod vault;
pub mod view;
pub mod view_state;
pub mod watcher;
pub mod write;
