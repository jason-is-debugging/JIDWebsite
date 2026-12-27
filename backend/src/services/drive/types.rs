//! 网盘接口的响应结构体。
//!
//! 拆出来单独放 —— 这些类型被 handler 大量引用，
//! 混在业务逻辑里会让 `drive.rs` 涨到近千行。

use chrono::Utc;

use crate::models::drive::{
    DriveAncestor, DriveNode, DriveNodeId, DriveNodeKind, DrivePermission, EffectivePermission,
    PermissionSource,
};
use crate::repositories::sqlx::DriveNodeWithPermission;

/// 访客侧打开的文件。
pub struct GuestFile {
    pub file: tokio::fs::File,
    pub size: u64,
    pub mime: String,
    pub name: String,
}

/// 树接口的响应。
#[derive(Debug, Clone)]
pub struct DriveTree {
    pub node: DriveTreeNode,
    pub items: Vec<DriveTreeItem>,
}

/// 树节点。
///
/// `has_children` 描述的是**这个节点自己**有没有子节点 —— **真实**存在性，
/// 不考虑权限。它是"空态判定"的唯一依据：
///
/// | 目录实际情况 | `has_children` | 前端应显示 |
/// | --- | --- | --- |
/// | 真的没有子节点 | `false` | 「这个目录是空的」 |
/// | 有子节点但全是私有的 | `true` | 「这个目录没有公开内容」 |
///
/// ⚠️ **只给布尔值，不给数量** —— 数量会泄露私有节点的存在与结构。
/// 访客看不到的目录本来就 404，这个字段只在访客能看到该目录时才有意义。
#[derive(Debug, Clone)]
pub struct DriveTreeNode {
    pub id: DriveNodeId,
    pub parent_id: Option<DriveNodeId>,
    pub name: String,
    pub kind: DriveNodeKind,
    /// 这个节点**实际**有没有子节点（不考虑权限）。
    pub has_children: bool,
}

impl DriveTreeNode {
    /// 从节点构造。`has_children` 由调用方给定 —— 口径不同（访客真实 vs 后台真实），
    /// 放在参数里比在这里猜更安全。
    pub(crate) fn new(node: &DriveNode, has_children: bool) -> Self {
        Self {
            id: node.id,
            parent_id: node.parent_id,
            name: node.name.clone(),
            kind: node.kind,
            has_children,
        }
    }
}

/// 树里的一个子项。
#[derive(Debug, Clone)]
pub struct DriveTreeItem {
    pub id: DriveNodeId,
    pub parent_id: Option<DriveNodeId>,
    pub name: String,
    pub kind: DriveNodeKind,
    /// 这一项自己有没有子节点。文件恒为 `false`。
    pub has_children: bool,
    pub created_at: chrono::DateTime<Utc>,
    pub updated_at: chrono::DateTime<Utc>,
}

impl DriveTreeItem {
    /// 从带权限的节点构造。
    ///
    /// `has_children` 描述的是"**这一项自己**有没有子节点"，
    /// 不是"它所在的目录"。文件恒为 `false`。
    pub(crate) fn from(found: &DriveNodeWithPermission, has_children: bool) -> Self {
        Self {
            id: found.node.id,
            parent_id: found.node.parent_id,
            name: found.node.name.clone(),
            kind: found.node.kind,
            has_children: has_children && found.node.kind == DriveNodeKind::Dir,
            created_at: found.node.created_at,
            updated_at: found.node.updated_at,
        }
    }
}

/// 内容列表的响应。
///
/// 访客侧条目是 `DriveNodeBrief`（不含权限字段），
/// 后台侧条目是 `DriveNodeAdmin`（含全部权限字段）—— 用泛型把两者区分开，
/// 免得某一端不小心复用了另一端的条目类型。
#[derive(Debug, Clone)]
pub struct DriveChildren<T> {
    pub node: DriveTreeNode,
    pub items: Vec<T>,
}

/// 访客侧节点摘要。**不含 permission 字段** —— 下发了等于泄露。
#[derive(Debug, Clone)]
pub struct DriveNodeBrief {
    pub id: DriveNodeId,
    pub parent_id: Option<DriveNodeId>,
    pub name: String,
    pub kind: DriveNodeKind,
    pub size: i64,
    pub mime: Option<String>,
    pub created_at: chrono::DateTime<Utc>,
    pub updated_at: chrono::DateTime<Utc>,
}

impl From<&DriveNode> for DriveNodeBrief {
    fn from(node: &DriveNode) -> Self {
        Self {
            id: node.id,
            parent_id: node.parent_id,
            name: node.name.clone(),
            kind: node.kind,
            size: node.size,
            mime: node.mime.clone(),
            created_at: node.created_at,
            updated_at: node.updated_at,
        }
    }
}

/// 后台侧节点。含全部权限字段。
#[derive(Debug, Clone)]
pub struct DriveNodeAdmin {
    pub id: DriveNodeId,
    pub parent_id: Option<DriveNodeId>,
    pub name: String,
    pub kind: DriveNodeKind,
    pub path: String,
    pub size: i64,
    pub mime: Option<String>,
    pub permission: DrivePermission,
    pub effective_permission: EffectivePermission,
    pub permission_source: PermissionSource,
    pub permission_source_node_id: Option<DriveNodeId>,
    pub permission_source_node_name: Option<String>,
    pub permission_source_path: Option<String>,
    pub blocked_by_node_id: Option<DriveNodeId>,
    pub blocked_by_node_name: Option<String>,
    pub blocked_by_node_path: Option<String>,
    pub sort_order: i32,
    pub created_at: chrono::DateTime<Utc>,
    pub updated_at: chrono::DateTime<Utc>,
    pub download_url: Option<String>,
    pub content_url: Option<String>,
    /// 文件被引用的次数（文章 / 站点配置）。R-06。
    pub ref_count: i64,
    /// 下载次数。N-13。
    pub download_count: i64,
}

/// 访客侧节点详情。
///
/// **不含权限字段** —— 祖先链是路径信息，不泄露权限状态。
#[derive(Debug, Clone)]
pub struct GuestNodeDetail {
    pub node: DriveNodeBrief,
    /// 祖先链，从根到直接父节点，不含自身。根节点是空数组。
    pub ancestors: Vec<DriveAncestor>,
    pub download_url: Option<String>,
    pub content_url: Option<String>,
}

/// 后台侧节点详情。
#[derive(Debug, Clone)]
pub struct DriveNodeDetail {
    pub id: DriveNodeId,
    pub parent_id: Option<DriveNodeId>,
    pub name: String,
    pub kind: DriveNodeKind,
    pub path: String,
    pub size: i64,
    pub mime: Option<String>,
    pub permission: DrivePermission,
    pub effective_permission: EffectivePermission,
    pub permission_source: PermissionSource,
    pub permission_source_node_id: Option<DriveNodeId>,
    pub permission_source_node_name: Option<String>,
    pub permission_source_path: Option<String>,
    pub blocked_by_node_id: Option<DriveNodeId>,
    pub blocked_by_node_name: Option<String>,
    pub blocked_by_node_path: Option<String>,
    pub sort_order: i32,
    pub created_at: chrono::DateTime<Utc>,
    pub updated_at: chrono::DateTime<Utc>,
    pub ancestors: Vec<DriveAncestor>,
    pub download_url: Option<String>,
    pub content_url: Option<String>,
    /// 文件被引用的次数（文章 / 站点配置）。R-06。
    pub ref_count: i64,
    /// 下载次数。N-13。
    pub download_count: i64,
}

/// 删除结果。
#[derive(Debug, Clone)]
pub struct DeleteResult {
    pub deleted: bool,
    pub deleted_nodes: i64,
    pub deleted_files: i64,
    pub deleted_dirs: i64,
    pub freed_bytes: i64,
}

/// 批量权限设置的结果。
#[derive(Debug, Clone)]
pub struct BatchPermissionResult {
    pub updated: usize,
    pub permission: DrivePermission,
    pub nodes: Vec<PermissionSummary>,
}

/// 批量权限设置里每个节点的摘要。
#[derive(Debug, Clone)]
pub struct PermissionSummary {
    pub id: DriveNodeId,
    pub name: String,
    pub permission: DrivePermission,
    pub effective_permission: EffectivePermission,
}
