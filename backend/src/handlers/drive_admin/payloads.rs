//! 后台网盘接口的响应体结构与转换。
//!
//! 单独放一个模块 —— payload 定义占了近 200 行，
//! 混在 handler 里会让文件超限。

use serde::Serialize;

use crate::models::drive::{DriveNodeKind, DrivePermission, EffectivePermission, PermissionSource};
use crate::services::drive::{BatchPermissionResult, DriveNodeAdmin, DriveNodeDetail};

/// 后台树响应。结构与访客侧完全一致（前端可复用同一个组件）。
#[derive(Debug, Serialize)]
pub struct AdminTreeResponse {
    pub node: AdminTreeNodePayload,
    pub items: Vec<AdminTreeItemPayload>,
}

/// 树节点本体。
#[derive(Debug, Serialize)]
pub struct AdminTreeNodePayload {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub name: String,
    pub kind: DriveNodeKind,
    /// 这个节点**实际**有没有子节点（不考虑权限）。
    ///
    /// 与访客侧同名同义 —— 后台不剪枝，两个口径天然一致。
    pub has_children: bool,
}

/// 树里的一个子项。
#[derive(Debug, Serialize)]
pub struct AdminTreeItemPayload {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub name: String,
    pub kind: DriveNodeKind,
    pub has_children: bool,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

/// 后台内容列表的响应。
#[derive(Debug, Serialize)]
pub struct AdminChildrenResponse {
    pub node: AdminTreeNodePayload,
    pub items: Vec<DriveNodeAdminPayload>,
}

/// 后台节点。含全部权限字段。
#[derive(Debug, Serialize)]
pub struct DriveNodeAdminPayload {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub name: String,
    pub kind: DriveNodeKind,
    pub path: String,
    pub size: i64,
    pub mime: Option<String>,
    pub permission: DrivePermission,
    pub effective_permission: EffectivePermission,
    pub permission_source: PermissionSource,
    pub permission_source_node_id: Option<i64>,
    pub permission_source_node_name: Option<String>,
    pub permission_source_path: Option<String>,
    pub blocked_by_node_id: Option<i64>,
    pub blocked_by_node_name: Option<String>,
    pub blocked_by_node_path: Option<String>,
    pub sort_order: i32,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    /// 文件被文章 / 站点配置引用的次数。
    pub ref_count: i64,
    /// 文件下载次数。
    pub download_count: i64,
}

/// 后台节点详情。
#[derive(Debug, Serialize)]
pub struct DriveNodeDetailPayload {
    #[serde(flatten)]
    pub node: DriveNodeAdminPayload,
    pub ancestors: Vec<AncestorPayload>,
    pub download_url: Option<String>,
    pub content_url: Option<String>,
}

/// 祖先链里的一环。
#[derive(Debug, Serialize)]
pub struct AncestorPayload {
    pub id: i64,
    pub name: String,
    pub path: String,
}

/// 删除结果。
#[derive(Debug, Serialize)]
pub struct DeleteResponse {
    pub deleted: bool,
    pub deleted_nodes: i64,
    pub deleted_files: i64,
    pub deleted_dirs: i64,
    pub freed_bytes: i64,
}

/// 批量权限设置的结果。
#[derive(Debug, Serialize)]
pub struct BatchPermissionResponse {
    pub updated: usize,
    pub permission: DrivePermission,
    pub nodes: Vec<PermissionSummaryPayload>,
}

/// 批量结果里每个节点的摘要。
#[derive(Debug, Serialize)]
pub struct PermissionSummaryPayload {
    pub id: i64,
    pub name: String,
    pub permission: DrivePermission,
    pub effective_permission: EffectivePermission,
}

/// 后台节点 → 响应体。
pub fn admin_payload(node: &DriveNodeAdmin) -> DriveNodeAdminPayload {
    DriveNodeAdminPayload {
        id: node.id,
        parent_id: node.parent_id,
        name: node.name.clone(),
        kind: node.kind,
        path: node.path.clone(),
        size: node.size,
        mime: node.mime.clone(),
        permission: node.permission,
        effective_permission: node.effective_permission,
        permission_source: node.permission_source,
        permission_source_node_id: node.permission_source_node_id,
        permission_source_node_name: node.permission_source_node_name.clone(),
        permission_source_path: node.permission_source_path.clone(),
        blocked_by_node_id: node.blocked_by_node_id,
        blocked_by_node_name: node.blocked_by_node_name.clone(),
        blocked_by_node_path: node.blocked_by_node_path.clone(),
        sort_order: node.sort_order,
        created_at: node.created_at,
        updated_at: node.updated_at,
        ref_count: node.ref_count,
        download_count: node.download_count,
    }
}

/// 节点详情 → 响应体。
pub fn detail_payload(detail: &DriveNodeDetail) -> DriveNodeDetailPayload {
    DriveNodeDetailPayload {
        node: DriveNodeAdminPayload {
            id: detail.id,
            parent_id: detail.parent_id,
            name: detail.name.clone(),
            kind: detail.kind,
            path: detail.path.clone(),
            size: detail.size,
            mime: detail.mime.clone(),
            permission: detail.permission,
            effective_permission: detail.effective_permission,
            permission_source: detail.permission_source,
            permission_source_node_id: detail.permission_source_node_id,
            permission_source_node_name: detail.permission_source_node_name.clone(),
            permission_source_path: detail.permission_source_path.clone(),
            blocked_by_node_id: detail.blocked_by_node_id,
            blocked_by_node_name: detail.blocked_by_node_name.clone(),
            blocked_by_node_path: detail.blocked_by_node_path.clone(),
            sort_order: detail.sort_order,
            created_at: detail.created_at,
            updated_at: detail.updated_at,
            ref_count: detail.ref_count,
            download_count: detail.download_count,
        },
        ancestors: detail
            .ancestors
            .iter()
            .map(|a| AncestorPayload {
                id: a.id,
                name: a.name.clone(),
                path: a.path.clone(),
            })
            .collect(),
        download_url: detail.download_url.clone(),
        content_url: detail.content_url.clone(),
    }
}

/// 批量权限结果 → 响应体。
pub fn batch_payload(result: &BatchPermissionResult) -> BatchPermissionResponse {
    BatchPermissionResponse {
        updated: result.updated,
        permission: result.permission,
        nodes: result
            .nodes
            .iter()
            .map(|n| PermissionSummaryPayload {
                id: n.id,
                name: n.name.clone(),
                permission: n.permission,
                effective_permission: n.effective_permission,
            })
            .collect(),
    }
}
