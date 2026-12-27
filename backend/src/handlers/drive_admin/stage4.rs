//! 阶段四网盘扩展接口：搜索、Markdown 在线编辑、一键媒体目录。

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, ErrorCode};
use crate::repositories::sqlx::SearchRole as Role;
use crate::response::ApiResponse;
use crate::services::drive::stage4::{FileSearchResult, MarkdownDocument, MediaDirsResult};
use crate::state::AppState;

/// 搜索查询参数。
#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    #[serde(default)]
    pub keyword: Option<String>,
    #[serde(default)]
    pub limit: Option<i64>,
}

/// 搜索结果条目。
#[derive(Debug, Serialize)]
pub struct SearchItemPayload {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub size: i64,
    pub mime: Option<String>,
    pub full_path: String,
    pub parent_id: Option<i64>,
    pub download_count: i64,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

/// 搜索响应。
#[derive(Debug, Serialize)]
pub struct SearchResponse {
    pub items: Vec<SearchItemPayload>,
    pub total: usize,
    pub keyword: String,
}

/// Markdown 读取响应。
#[derive(Debug, Serialize)]
pub struct MarkdownPayload {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub content: String,
    pub size: i64,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

/// Markdown 保存请求。
#[derive(Debug, Deserialize)]
pub struct SaveMarkdownRequest {
    pub content: String,
}

/// 一键建媒体目录响应。
#[derive(Debug, Serialize)]
pub struct MediaDirsPayload {
    pub created: Vec<i64>,
    pub existing: Vec<String>,
}

/// `GET /api/drive/search`（游客）/ `GET /api/admin/drive/search`（管理员）
///
/// 按文件名模糊匹配，结果带完整路径。游客侧在 SQL 层剪掉不可见节点。
pub async fn search(
    State(state): State<AppState>,
    Query(query): Query<SearchQuery>,
    role: Role,
) -> Result<Response, AppError> {
    let keyword = query.keyword.unwrap_or_default();
    let items = state
        .drive_service()
        .search_files(&keyword, role, query.limit.unwrap_or(50))
        .await?;

    let data = SearchResponse {
        items: items.iter().map(item_payload).collect(),
        total: items.len(),
        keyword,
    };
    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// 游客搜索入口。
pub async fn guest_search(
    State(state): State<AppState>,
    Query(query): Query<SearchQuery>,
) -> Result<Response, AppError> {
    search(State(state), Query(query), Role::Guest).await
}

/// 后台搜索入口。
pub async fn admin_search(
    State(state): State<AppState>,
    Query(query): Query<SearchQuery>,
) -> Result<Response, AppError> {
    search(State(state), Query(query), Role::Admin).await
}

/// `GET /api/admin/drive/nodes/{id}/markdown`
///
/// 需管理员。读取 Markdown 源码供在线编辑。
pub async fn read_markdown(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let doc = state.drive_service().read_markdown(id).await?;
    Ok((StatusCode::OK, ApiResponse::ok(markdown_payload(&doc))).into_response())
}

/// `PUT /api/admin/drive/nodes/{id}/markdown`
///
/// 需管理员。原子保存 Markdown 源码回磁盘。
pub async fn save_markdown(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    body: Result<Json<SaveMarkdownRequest>, axum::extract::rejection::JsonRejection>,
) -> Result<Response, AppError> {
    let Json(req) = body.map_err(|e| {
        tracing::debug!(error = %e, "Markdown 保存请求体解析失败");
        AppError::business(ErrorCode::ParamMissing)
    })?;

    let detail = state
        .drive_service()
        .save_markdown(id, &req.content)
        .await?;

    Ok((
        StatusCode::OK,
        ApiResponse::ok(crate::handlers::drive_admin::payloads::detail_payload(
            &detail,
        )),
    )
        .into_response())
}

/// `POST /api/admin/drive/media-dirs`
///
/// 需管理员。一键创建 `media/images|videos|attachments`。
pub async fn ensure_media_dirs(State(state): State<AppState>) -> Result<Response, AppError> {
    let result: MediaDirsResult = state.drive_service().ensure_media_dirs().await?;
    let data = MediaDirsPayload {
        created: result.created.iter().map(|d| d.id).collect(),
        existing: result.existing,
    };
    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

fn item_payload(item: &FileSearchResult) -> SearchItemPayload {
    SearchItemPayload {
        id: item.id,
        name: item.name.clone(),
        kind: item.kind.as_str().to_string(),
        size: item.size,
        mime: item.mime.clone(),
        full_path: item.full_path.clone(),
        parent_id: item.parent_id,
        download_count: item.download_count,
        updated_at: item.updated_at,
    }
}

fn markdown_payload(doc: &MarkdownDocument) -> MarkdownPayload {
    MarkdownPayload {
        id: doc.id,
        name: doc.name.clone(),
        path: doc.path.clone(),
        content: doc.content.clone(),
        size: doc.size,
        updated_at: doc.updated_at,
    }
}
