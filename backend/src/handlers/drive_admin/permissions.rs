//! 后台网盘的权限接口：设置单个 / 批量设置。

use axum::extract::{Json, Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

use crate::error::{AppError, ErrorCode};
use crate::models::drive::DrivePermission;
use crate::response::ApiResponse;
use crate::state::AppState;

use super::payloads::{batch_payload, detail_payload};

/// 设置权限的请求体。
#[derive(Debug, Deserialize)]
pub struct PermissionRequest {
    pub permission: String,
}

/// 批量设置权限的请求体。
#[derive(Debug, Deserialize)]
pub struct BatchPermissionRequest {
    pub node_ids: Vec<i64>,
    pub permission: String,
}

/// `PUT /api/admin/drive/nodes/{id}/permission`
///
/// 需管理员。设置单个节点的权限。
///
/// 响应里的 `effective_permission` 是**重算过的** ——
/// 改一个节点会影响它自己与所有子孙的生效权限。
pub async fn set_permission(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    body: Result<axum::Json<PermissionRequest>, axum::extract::rejection::JsonRejection>,
) -> Result<Response, AppError> {
    let Json(req) = body.map_err(|e| {
        tracing::debug!(error = %e, "设置权限请求体解析失败");
        AppError::business(ErrorCode::ParamMissing)
    })?;

    let permission = parse_permission(&req.permission)?;

    let detail = state.drive_service().set_permission(id, permission).await?;

    Ok((StatusCode::OK, ApiResponse::ok(detail_payload(&detail))).into_response())
}

/// `PUT /api/admin/drive/nodes/permissions`
///
/// 需管理员。批量设置权限。**原子**：任一节点不存在则整个请求失败。
pub async fn set_permissions_batch(
    State(state): State<AppState>,
    body: Result<axum::Json<BatchPermissionRequest>, axum::extract::rejection::JsonRejection>,
) -> Result<Response, AppError> {
    let Json(req) = body.map_err(|e| {
        tracing::debug!(error = %e, "批量设置权限请求体解析失败");
        AppError::business(ErrorCode::ParamMissing)
    })?;

    let permission = parse_permission(&req.permission)?;

    let result = state
        .drive_service()
        .set_permissions_batch(&req.node_ids, permission)
        .await?;

    Ok((StatusCode::OK, ApiResponse::ok(batch_payload(&result))).into_response())
}

/// 解析权限枚举。非法值返回 `10002`。
fn parse_permission(value: &str) -> Result<DrivePermission, AppError> {
    DrivePermission::parse(value)
        .ok_or_else(|| AppError::business_with(ErrorCode::ParamInvalid, "参数格式不正确"))
}
