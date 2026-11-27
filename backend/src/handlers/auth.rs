//! 认证与会话接口。

use axum::extract::{Extension, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, ErrorCode};
use crate::middleware::auth::CurrentAdmin;
use crate::response::ApiResponse;
use crate::state::AppState;

/// 登录请求体。
#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

/// 登录响应。
#[derive(Debug, Serialize)]
pub struct LoginResponse {
    /// 会话 token 明文，仅此一次返回。
    pub token: String,
    pub expires_at: chrono::DateTime<chrono::Utc>,
    pub admin: AdminInfo,
}

/// 管理员信息。
#[derive(Debug, Serialize)]
pub struct AdminInfo {
    pub id: i64,
    pub username: String,
    /// 固定 `admin`。本站只有两级角色。
    pub role: &'static str,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// 当前用户响应。
#[derive(Debug, Serialize)]
pub struct MeResponse {
    pub id: i64,
    pub username: String,
    pub role: &'static str,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub session: SessionInfo,
}

/// 会话信息。
#[derive(Debug, Serialize)]
pub struct SessionInfo {
    pub expires_at: chrono::DateTime<chrono::Utc>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub last_used_at: chrono::DateTime<chrono::Utc>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
}

/// 登出响应。
#[derive(Debug, Serialize)]
pub struct LogoutResponse {
    pub logged_out: bool,
}

/// `POST /api/auth/login`
pub async fn login(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    body: Result<axum::Json<LoginRequest>, axum::extract::rejection::JsonRejection>,
) -> Result<Response, AppError> {
    let Json(req) = body.map_err(|e| {
        tracing::debug!(error = %e, "登录请求体解析失败");
        AppError::business(ErrorCode::ParamMissing)
    })?;

    let ip = client_ip(&headers);
    let user_agent = headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.chars().take(512).collect::<String>());

    let result = state
        .auth_service()
        .login(&req.username, &req.password, &ip, user_agent.as_deref())
        .await?;

    let data = LoginResponse {
        token: result.token.clone(),
        expires_at: result.expires_at,
        admin: AdminInfo {
            id: result.admin.id,
            username: result.admin.username.clone(),
            role: "admin",
            created_at: result.admin.created_at,
        },
    };

    let mut response = (StatusCode::OK, ApiResponse::ok(data)).into_response();

    let cookie = session_cookie(&result.token, state.config().session_max_age());
    if let Ok(value) = axum::http::HeaderValue::from_str(&cookie) {
        response
            .headers_mut()
            .insert(axum::http::header::SET_COOKIE, value);
    }

    Ok(response)
}

/// `POST /api/auth/logout`
///
/// 幂等：重复调用也返回成功。
pub async fn logout(
    State(state): State<AppState>,
    Extension(admin): Extension<CurrentAdmin>,
) -> Result<Response, AppError> {
    state.auth_service().logout(&admin.token_hash).await?;

    let mut response = (
        StatusCode::OK,
        ApiResponse::ok(LogoutResponse { logged_out: true }),
    )
        .into_response();

    // 清 Cookie。
    let clear = cleared_session_cookie();
    if let Ok(value) = axum::http::HeaderValue::from_str(&clear) {
        response
            .headers_mut()
            .insert(axum::http::header::SET_COOKIE, value);
    }

    Ok(response)
}

/// `GET /api/auth/me`
pub async fn me(
    State(state): State<AppState>,
    Extension(admin): Extension<CurrentAdmin>,
) -> Result<impl IntoResponse, AppError> {
    let session = state
        .auth_service()
        .current_session(&admin.token_hash)
        .await?;

    let created_at = state
        .auth_service()
        .authenticate_session_admin(&admin.token_hash)
        .await?;

    Ok(ApiResponse::ok(MeResponse {
        id: admin.id,
        username: admin.username.clone(),
        role: "admin",
        created_at,
        session: SessionInfo {
            expires_at: session.expires_at,
            created_at: session.created_at,
            last_used_at: session.last_used_at,
            ip_address: session.ip_address,
            user_agent: session.user_agent,
        },
    }))
}

/// 生成会话 Cookie。
///
/// `HttpOnly` 防 XSS 读取，`SameSite=Lax` 防 CSRF。`Secure` 由部署层在 HTTPS 下保证。
pub fn session_cookie(token: &str, max_age_secs: i64) -> String {
    format!("jid_session={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age_secs}")
}

/// 生成清除 Cookie 的头。
pub fn cleared_session_cookie() -> String {
    "jid_session=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0".to_string()
}

/// 取客户端 IP。
fn client_ip(headers: &axum::http::HeaderMap) -> String {
    if let Some(forwarded) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
        if let Some(first) = forwarded.split(',').next() {
            let trimmed = first.trim();
            if !trimmed.is_empty() {
                return trimmed.chars().take(45).collect();
            }
        }
    }

    headers
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.chars().take(45).collect())
        .unwrap_or_else(|| "unknown".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_cookie_has_security_attributes() {
        let cookie = session_cookie("token123", 604800);
        assert!(cookie.contains("jid_session=token123"));
        assert!(cookie.contains("HttpOnly"));
        assert!(cookie.contains("SameSite=Lax"));
        assert!(cookie.contains("Path=/"));
        assert!(cookie.contains("Max-Age=604800"));
    }

    #[test]
    fn cleared_cookie_zeroes_max_age() {
        let cookie = cleared_session_cookie();
        assert!(cookie.contains("Max-Age=0"));
        assert!(cookie.contains("jid_session="));
    }

    #[test]
    fn client_ip_prefers_forwarded_header() {
        let mut headers = axum::http::HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            axum::http::HeaderValue::from_static("1.2.3.4, 5.6.7.8"),
        );
        assert_eq!(client_ip(&headers), "1.2.3.4");
    }

    #[test]
    fn client_ip_falls_back_to_unknown() {
        let headers = axum::http::HeaderMap::new();
        assert_eq!(client_ip(&headers), "unknown");
    }
}
