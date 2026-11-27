//! 首次初始化接口。
//!
//! 初始化只能做一次，已初始化时返回 `70001` 且不修改任何数据。

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, ErrorCode};
use crate::models::SetupStatus;
use crate::response::ApiResponse;
use crate::state::AppState;

/// 创建管理员的请求体。
#[derive(Debug, Deserialize)]
pub struct CreateAdminRequest {
    pub username: String,
    pub password: String,
    pub password_confirm: String,
}

/// 创建管理员的响应。
#[derive(Debug, Serialize)]
pub struct CreateAdminResponse {
    pub id: i64,
    pub username: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    /// 会话 token 明文，仅此一次返回。
    pub token: String,
    pub expires_at: chrono::DateTime<chrono::Utc>,
}

/// `GET /api/setup/status`
///
/// 查询站点是否已初始化。判据是"数据库里是否已存在管理员账号"。
pub async fn status(State(state): State<AppState>) -> Result<impl IntoResponse, AppError> {
    let status = state.setup_service().status().await?;
    Ok(ApiResponse::ok(status))
}

/// `POST /api/setup/admin`
///
/// 创建第一个管理员，成功时直接返回 token 自动登录。
pub async fn create_admin(
    State(state): State<AppState>,
    body: Result<axum::Json<CreateAdminRequest>, axum::extract::rejection::JsonRejection>,
) -> Result<Response, AppError> {
    let Json(req) = body.map_err(|e| {
        tracing::debug!(error = %e, "初始化请求体解析失败");
        AppError::business(ErrorCode::ParamMissing)
    })?;

    let result = state
        .setup_service()
        .create_admin(
            &req.username,
            &req.password,
            &req.password_confirm,
            state.config().session_ttl_secs,
        )
        .await?;

    let data = CreateAdminResponse {
        id: result.admin.id,
        username: result.admin.username.clone(),
        created_at: result.admin.created_at,
        token: result.token.clone(),
        expires_at: result.expires_at,
    };

    let mut response = (StatusCode::CREATED, ApiResponse::ok(data)).into_response();

    // 同时下发 Cookie，让前端刷新页面后仍是登录态。
    let cookie =
        crate::handlers::auth::session_cookie(&result.token, state.config().session_max_age());
    if let Ok(value) = axum::http::HeaderValue::from_str(&cookie) {
        response
            .headers_mut()
            .insert(axum::http::header::SET_COOKIE, value);
    }

    Ok(response)
}

/// 重新导出的状态类型，方便路由层引用。
pub type SetupStatusResponse = ApiResponse<SetupStatus>;
