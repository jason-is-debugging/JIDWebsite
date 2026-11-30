//! 认证中间件。
//!
//! 令牌有两个来源：HttpOnly Cookie（主）与 `Authorization: Bearer`（辅）。
//! 两者任一有效即视为已登录。校验成功后把当前管理员写入请求扩展。

use axum::extract::{FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::HeaderMap;
use axum::middleware::Next;
use axum::response::Response;

use crate::error::{AppError, ErrorCode};
use crate::middleware::SESSION_COOKIE;
use crate::models::{AdminId, AdminUser};
use crate::state::AppState;

/// 请求扩展里存放当前登录的管理员。
#[derive(Clone, Debug)]
pub struct CurrentAdmin {
    pub id: AdminId,
    pub username: String,
    /// 当前会话的 token 摘要。登出时用它删会话。
    pub token_hash: String,
}

/// 从请求里提取 token。
///
/// 优先用 `Authorization` 头（Axios 拦截器注入），没有再回落到 Cookie。
pub fn extract_token(request: &Request) -> Option<String> {
    if let Some(auth) = request
        .headers()
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        let bearer = auth
            .strip_prefix("Bearer ")
            .or_else(|| auth.strip_prefix("bearer "));
        if let Some(token) = bearer {
            let trimmed = token.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }

    request
        .headers()
        .get(axum::http::header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|cookies| parse_cookie(cookies, SESSION_COOKIE))
}

/// 从 Cookie 头里取指定名字的值。
pub fn parse_cookie(cookie_header: &str, name: &str) -> Option<String> {
    for part in cookie_header.split(';') {
        let part = part.trim();
        if let Some(rest) = part.strip_prefix(name) {
            if let Some(value) = rest.strip_prefix('=') {
                let decoded = value.trim();
                if !decoded.is_empty() {
                    return Some(decoded.to_string());
                }
            }
        }
    }
    None
}

/// 鉴权中间件。未登录返回 `20001` / `20005`。
pub async fn handle(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let (parts, body) = request.into_parts();

    let token = extract_token_from_parts(&parts)
        .ok_or_else(|| AppError::business(ErrorCode::Unauthenticated))?;

    let admin = state.auth_service().authenticate(&token).await?;

    let mut parts = parts;
    parts.extensions.insert(CurrentAdmin {
        id: admin.id,
        username: admin.username.clone(),
        token_hash: crate::services::crypto::token_digest(&token),
    });

    Ok(next.run(Request::from_parts(parts, body)).await)
}

/// 从请求头里取 token。
///
/// 与 [`extract_token`] 同逻辑，但接受 `HeaderMap` 而不是完整的 `Request` ——
/// 访客侧的计数逻辑只需要头。
pub fn extract_token_from_headers(headers: &HeaderMap) -> Option<String> {
    if let Some(auth) = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        let bearer = auth
            .strip_prefix("Bearer ")
            .or_else(|| auth.strip_prefix("bearer "));
        if let Some(token) = bearer {
            let trimmed = token.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }

    headers
        .get(axum::http::header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|cookies| parse_cookie(cookies, SESSION_COOKIE))
}

/// 从请求的各个部分里找 token。
fn extract_token_from_parts(parts: &Parts) -> Option<String> {
    extract_token_from_headers(&parts.headers)
}

/// 提取当前管理员。handler 里用 `Extension<CurrentAdmin>` 拿。
pub struct AdminContext(pub CurrentAdmin);

impl<S: Send + Sync> FromRequestParts<S> for AdminContext {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<CurrentAdmin>()
            .map(|a| AdminContext(a.clone()))
            .ok_or_else(|| AppError::business(ErrorCode::Unauthenticated))
    }
}

/// 供 handler 使用的当前管理员信息。
pub type CurrentUser = AdminUser;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_target_cookie() {
        let header = "other=1; jid_session=abc123; another=2";
        assert_eq!(
            parse_cookie(header, "jid_session"),
            Some("abc123".to_string())
        );
    }

    #[test]
    fn parses_cookie_without_spaces() {
        assert_eq!(
            parse_cookie("jid_session=xyz", "jid_session"),
            Some("xyz".to_string())
        );
    }

    #[test]
    fn missing_cookie_returns_none() {
        assert_eq!(parse_cookie("other=1", "jid_session"), None);
    }

    #[test]
    fn empty_cookie_value_returns_none() {
        assert_eq!(parse_cookie("jid_session=", "jid_session"), None);
    }

    #[test]
    fn cookie_name_must_match_exactly() {
        // 不能把 `x_jid_session` 当成 `jid_session`
        assert_eq!(parse_cookie("x_jid_session=abc", "jid_session"), None);
    }

    #[test]
    fn empty_cookie_header_returns_none() {
        assert_eq!(parse_cookie("", "jid_session"), None);
    }
}
