//! 访问日志中间件。
//!
//! 记录方法、路径、状态、耗时、IP。不记录 `Authorization` 头与请求体中的密码字段。

use std::time::Instant;

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;

use crate::middleware::request_id::extract_request_id;

/// 慢请求阈值（毫秒）。超过则单独打一条 warn。
const SLOW_REQUEST_MS: u128 = 1000;

/// 处理请求。
pub async fn handle(request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_string();
    let query = request.uri().query().map(str::to_string);
    let request_id = extract_request_id(&request).map(str::to_string);
    let ip = client_ip(&request);
    let user_agent = request
        .headers()
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|v| truncate(v, 256));

    let started = Instant::now();
    let mut response = next.run(request).await;
    let duration_ms = started.elapsed().as_millis();

    let status = response.status().as_u16();

    // 响应头带上耗时，前端与运维都能直接看到。
    if let Ok(value) = axum::http::HeaderValue::from_str(&duration_ms.to_string()) {
        response
            .headers_mut()
            .insert("x-response-time-ms", value);
    }

    // tracing 的 level 必须是编译期常量，所以这里分三路写。
    let request_id = request_id.as_deref().unwrap_or("-");
    let ip = ip.as_deref().unwrap_or("-");
    let user_agent = user_agent.as_deref().unwrap_or("-");

    if status >= 500 {
        tracing::error!(
            target: "http_access",
            request_id,
            method = %method,
            path = %path,
            query = query.as_deref().unwrap_or("-"),
            status,
            duration_ms,
            ip,
            user_agent,
            "请求完成"
        );
    } else if status >= 400 {
        tracing::warn!(
            target: "http_access",
            request_id,
            method = %method,
            path = %path,
            query = query.as_deref().unwrap_or("-"),
            status,
            duration_ms,
            ip,
            user_agent,
            "请求完成"
        );
    } else {
        tracing::info!(
            target: "http_access",
            request_id,
            method = %method,
            path = %path,
            query = query.as_deref().unwrap_or("-"),
            status,
            duration_ms,
            ip,
            user_agent,
            "请求完成"
        );
    }

    if duration_ms > SLOW_REQUEST_MS {
        tracing::warn!(
            request_id,
            method = %method,
            path = %path,
            duration_ms,
            "慢请求"
        );
    }

    response
}

/// 取客户端 IP。
///
/// `x-forwarded-for` 的第一段是原始客户端。取不到就用连接的对端地址。
fn client_ip(request: &Request) -> Option<String> {
    if let Some(forwarded) = request
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
    {
        if let Some(first) = forwarded.split(',').next() {
            let trimmed = first.trim();
            if !trimmed.is_empty() {
                return Some(truncate(trimmed, 45));
            }
        }
    }

    request
        .headers()
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .map(|v| truncate(v, 45))
}

/// 截断过长字符串，防止日志被单个超长头撑爆。
fn truncate(value: &str, max: usize) -> String {
    if value.len() <= max {
        value.to_string()
    } else {
        value.chars().take(max).collect()
    }
}

/// 脱敏 token：只留前 8 位。
///
/// token 泄露即等于泄露身份，日志里不能出现完整值。
pub fn mask_token(token: &str) -> String {
    if token.len() <= 8 {
        return "***".to_string();
    }
    format!("{}***", &token[..8])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_token_keeps_first_eight_chars() {
        assert_eq!(mask_token("abcdefgh12345678"), "abcdefgh***");
    }

    #[test]
    fn mask_short_token_fully_hides_it() {
        assert_eq!(mask_token("short"), "***");
    }

    #[test]
    fn truncate_limits_length() {
        let long = "a".repeat(300);
        assert_eq!(truncate(&long, 45).len(), 45);
    }

    #[test]
    fn truncate_keeps_short_values() {
        assert_eq!(truncate("short", 45), "short");
    }
}
