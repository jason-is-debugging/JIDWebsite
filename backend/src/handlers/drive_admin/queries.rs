//! 后台网盘的读取接口：树、详情、内容列表。

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

use crate::error::AppError;
use crate::response::ApiResponse;
use crate::state::AppState;

use super::payloads::{
    admin_payload, detail_payload, AdminChildrenResponse, AdminTreeItemPayload,
    AdminTreeNodePayload, AdminTreeResponse,
};

/// 树接口的查询参数。
#[derive(Debug, Deserialize)]
pub struct AdminTreeQuery {
    /// 要展开的节点 ID。省略 = 根节点。
    #[serde(default)]
    pub parent_id: Option<i64>,
}

/// `GET /api/admin/drive/tree`
///
/// 需管理员。完整树，**不剪枝**。
pub async fn tree(
    State(state): State<AppState>,
    Query(query): Query<AdminTreeQuery>,
) -> Result<Response, AppError> {
    let parent_id = super::resolve_parent_id(query.parent_id);

    let tree = state.drive_service().admin_tree(parent_id).await?;

    let data = AdminTreeResponse {
        node: AdminTreeNodePayload {
            id: tree.node.id,
            parent_id: tree.node.parent_id,
            name: tree.node.name.clone(),
            kind: tree.node.kind,
            has_children: tree.node.has_children,
        },
        items: tree
            .items
            .iter()
            .map(|i| AdminTreeItemPayload {
                id: i.id,
                parent_id: i.parent_id,
                name: i.name.clone(),
                kind: i.kind,
                has_children: i.has_children,
                created_at: i.created_at,
                updated_at: i.updated_at,
            })
            .collect(),
    };

    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// `GET /api/admin/drive/nodes/{id}`
///
/// 需管理员。节点详情（含生效权限与继承来源）。
pub async fn detail(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let detail = state.drive_service().admin_detail(id).await?;
    Ok((StatusCode::OK, ApiResponse::ok(detail_payload(&detail))).into_response())
}

/// `GET /api/admin/drive/nodes/{id}/children`
///
/// 需管理员。后台目录内容列表（不剪枝，含权限信息）。
pub async fn children(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let children = state.drive_service().admin_children(id).await?;

    let data = AdminChildrenResponse {
        node: AdminTreeNodePayload {
            id: children.node.id,
            parent_id: children.node.parent_id,
            name: children.node.name.clone(),
            kind: children.node.kind,
            has_children: children.node.has_children,
        },
        items: children.items.iter().map(admin_payload).collect(),
    };

    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}
