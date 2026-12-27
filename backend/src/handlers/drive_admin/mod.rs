//! 后台网盘接口。
//!
//! 契约后台文档 §一：完整树、节点详情、目录内容列表、新建文件夹、
//! 文件上传、重命名、移动、删除、权限设置（单个 + 批量）。
//!
//! **权限校验不在这里**，全在 service 层。
//! 认证由 `routes` 里的 auth 中间件统一处理。
//!
//! 按职责拆成几个子模块：
//!
//! | 模块 | 职责 |
//! | --- | --- |
//! | [`queries`] | 树、详情、内容列表 |
//! | [`mutations`] | 建目录、上传、改名、移动、删除 |
//! | [`permissions`] | 设置单个 / 批量权限 |
//! | [`payloads`] | 响应体结构与转换 |

mod mutations;
mod payloads;
mod permissions;
mod queries;
pub mod stage4;

pub use mutations::{create_dir, delete, move_node, rename, upload};
pub use permissions::{set_permission, set_permissions_batch};
pub use queries::{children, detail, tree};

/// 解析 `parent_id`。省略或非法都用根节点。
pub(crate) fn resolve_parent_id(parent_id: Option<i64>) -> i64 {
    match parent_id {
        Some(id) if id >= 1 => id,
        _ => 1,
    }
}
