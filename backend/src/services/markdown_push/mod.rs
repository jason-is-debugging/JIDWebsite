//! 本地 Markdown 推送（P 系列）。
//!
//! P-01 ~ P-08：解析 YAML front matter → 确认页 → 按冲突策略入库。
//! 按职责拆成三个文件：`front_matter`（纯解析）、`types`（数据结构）、`service`（入库）。

pub mod front_matter;
pub mod service;
pub mod taxonomy;
pub mod types;
