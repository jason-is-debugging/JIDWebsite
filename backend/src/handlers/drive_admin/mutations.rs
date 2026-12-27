//! 后台网盘的变更接口：建目录、上传、改名、移动、删除。

use axum::extract::{Json, Multipart, Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

use crate::error::{AppError, ErrorCode};
use crate::response::ApiResponse;
use crate::state::AppState;

use super::payloads::{detail_payload, DeleteResponse};

/// 删除接口的查询参数。
#[derive(Debug, Deserialize)]
pub struct DeleteQuery {
    /// 默认拒绝删除被引用的文件；显式传 true 才允许强制删除（R-05）。
    #[serde(default)]
    pub force: Option<bool>,
}

/// 新建文件夹的请求体。
#[derive(Debug, Deserialize)]
pub struct CreateDirRequest {
    pub parent_id: i64,
    pub name: String,
}

/// 重命名的请求体。
#[derive(Debug, Deserialize)]
pub struct RenameRequest {
    pub name: String,
}

/// 移动的请求体。
#[derive(Debug, Deserialize)]
pub struct MoveRequest {
    pub parent_id: i64,
}

/// `POST /api/admin/drive/nodes`
///
/// 需管理员。新建文件夹。
pub async fn create_dir(
    State(state): State<AppState>,
    body: Result<axum::Json<CreateDirRequest>, axum::extract::rejection::JsonRejection>,
) -> Result<Response, AppError> {
    let Json(req) = body.map_err(|e| {
        tracing::debug!(error = %e, "新建目录请求体解析失败");
        AppError::business(ErrorCode::ParamMissing)
    })?;

    let detail = state
        .drive_service()
        .create_dir(req.parent_id, &req.name)
        .await?;

    Ok((StatusCode::OK, ApiResponse::ok(detail_payload(&detail))).into_response())
}

/// `POST /api/admin/drive/nodes/{id}/upload`
///
/// 需管理员。文件上传（流式落盘）。
pub async fn upload(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    mut multipart: Multipart,
) -> Result<Response, AppError> {
    while let Some(item) = multipart.next_field().await.map_err(|e| {
        tracing::debug!(error = %e, "multipart 解析失败");
        AppError::business(ErrorCode::ParamMissing)
    })? {
        if item.name() != Some("file") {
            // 其它字段跳过：不认识的文件直接忽略，不让它占内存
            continue;
        }

        let filename = item.file_name().unwrap_or_default().to_string();

        // 把 multipart 的字段流转成统一的字节流类型。
        // 流的生命周期挂在 `multipart` 上，所以整个落盘过程都在这个作用域里完成。
        let mut chunks: crate::services::drive_upload::DriveUploadChunks<'_> =
            Box::pin(futures::StreamExt::map(item, |res| {
                res.map_err(|e| {
                    tracing::debug!(error = %e, "读取上传内容失败");
                    AppError::business(ErrorCode::InternalError)
                })
            }));

        let detail = state
            .drive_service()
            .upload_file(id, &filename, &mut chunks)
            .await?;

        return Ok((StatusCode::OK, ApiResponse::ok(detail_payload(&detail))).into_response());
    }

    // 整个 multipart 里没有 `file` 字段
    Err(AppError::business_with(
        ErrorCode::ParamMissing,
        "缺少必要参数",
    ))
}

/// `PUT /api/admin/drive/nodes/{id}`
///
/// 需管理员。重命名。
pub async fn rename(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    body: Result<axum::Json<RenameRequest>, axum::extract::rejection::JsonRejection>,
) -> Result<Response, AppError> {
    let Json(req) = body.map_err(|e| {
        tracing::debug!(error = %e, "重命名请求体解析失败");
        AppError::business(ErrorCode::ParamMissing)
    })?;

    let detail = state.drive_service().rename(id, &req.name).await?;
    Ok((StatusCode::OK, ApiResponse::ok(detail_payload(&detail))).into_response())
}

/// `PUT /api/admin/drive/nodes/{id}/location`
///
/// 需管理员。移动。
pub async fn move_node(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    body: Result<axum::Json<MoveRequest>, axum::extract::rejection::JsonRejection>,
) -> Result<Response, AppError> {
    let Json(req) = body.map_err(|e| {
        tracing::debug!(error = %e, "移动请求体解析失败");
        AppError::business(ErrorCode::ParamMissing)
    })?;

    let detail = state.drive_service().move_node(id, req.parent_id).await?;
    Ok((StatusCode::OK, ApiResponse::ok(detail_payload(&detail))).into_response())
}

/// `DELETE /api/admin/drive/nodes/{id}`
///
/// 需管理员。删除（递归）。
///
/// **请求体不含 `confirmed`** —— 二次确认是纯前端行为（B-30）。
pub async fn delete(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(query): Query<DeleteQuery>,
) -> Result<Response, AppError> {
    let result = state
        .drive_service()
        .delete(id, query.force.unwrap_or(false))
        .await?;

    let data = DeleteResponse {
        deleted: result.deleted,
        deleted_nodes: result.deleted_nodes,
        deleted_files: result.deleted_files,
        deleted_dirs: result.deleted_dirs,
        freed_bytes: result.freed_bytes,
    };

    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}
