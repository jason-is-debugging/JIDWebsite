//! 媒体引用维护接口（R-05 / R-06 / R-07）。

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::response::ApiResponse;
use crate::state::AppState;

/// 清理脏引用响应。
#[derive(Debug, Serialize)]
pub struct CleanupRefsResponse {
    pub deleted: i64,
}

/// 引用明细条目。
#[derive(Debug, Serialize)]
pub struct RefItemPayload {
    pub node_id: i64,
    pub ref_type: String,
    pub ref_id: i64,
    pub title: String,
}

/// 引用查询参数。
#[derive(Debug, Deserialize)]
pub struct RefQuery {
    /// 是否包含子树内的引用（目录查询用）。
    #[serde(default)]
    pub include_subtree: Option<bool>,
}

/// `POST /api/admin/media/cleanup-refs`
///
/// 需管理员。R-07：清理指向已删文章 / 已删配置项的脏引用。
pub async fn cleanup_refs(State(state): State<AppState>) -> Result<Response, AppError> {
    let deleted = state.blog_service().media_ref().cleanup_dirty().await?;
    Ok((
        StatusCode::OK,
        ApiResponse::ok(CleanupRefsResponse { deleted }),
    )
        .into_response())
}

/// `GET /api/admin/media/nodes/{id}/refs`
///
/// 需管理员。查看某节点（或整棵子树）的引用明细与文章标题。
pub async fn node_refs(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(query): Query<RefQuery>,
) -> Result<Response, AppError> {
    let media_ref = state.blog_service().media_ref();
    let ids = if query.include_subtree.unwrap_or(false) {
        media_ref.subtree_node_ids(id).await?
    } else {
        vec![id]
    };

    let refs = media_ref.list_refs_for_nodes(&ids).await?;
    let items: Vec<RefItemPayload> = refs
        .iter()
        .map(|r| RefItemPayload {
            node_id: id,
            ref_type: r.ref_type.as_str().to_string(),
            ref_id: r.ref_id,
            title: r.title.clone(),
        })
        .collect();

    #[derive(Serialize)]
    struct Data {
        count: usize,
        items: Vec<RefItemPayload>,
    }

    Ok((
        StatusCode::OK,
        ApiResponse::ok(Data {
            count: items.len(),
            items,
        }),
    )
        .into_response())
}
