//! 请求超时中间件。
//!
//! 超时返回统一错误体，不让请求无限挂着占连接。

use std::time::Duration;

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;

use crate::error::{AppError, ErrorCode};

/// 普通接口超时（秒）。契约 §四。
pub const DEFAULT_TIMEOUT_SECS: u64 = 15;

/// 健康检查超时（秒）。契约 §四。
pub const HEALTH_TIMEOUT_SECS: u64 = 2;

/// 处理请求。
pub async fn handle(request: Request, next: Next) -> Result<Response, AppError> {
    let timeout_secs = resolve_timeout(&request);

    match tokio::time::timeout(Duration::from_secs(timeout_secs), next.run(request)).await {
        Ok(response) => Ok(response),
        Err(_) => Err(AppError::business_with(
            ErrorCode::RateLimited,
            "请求处理超时，请稍后再试",
        )),
    }
}

/// 决定这条请求的超时时长。
///
/// 健康检查用更短的超时，因为它的用途是探活，卡住就等于服务不可用。
fn resolve_timeout(request: &Request) -> u64 {
    if request.uri().path().ends_with("/api/health") {
        HEALTH_TIMEOUT_SECS
    } else {
        DEFAULT_TIMEOUT_SECS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_check_uses_shorter_timeout() {
        assert_eq!(HEALTH_TIMEOUT_SECS, 2);
        // 健康检查卡住就等于服务不可用，所以它必须比普通接口更短。
        const { assert!(HEALTH_TIMEOUT_SECS < DEFAULT_TIMEOUT_SECS) };
    }

    #[test]
    fn health_path_resolves_to_health_timeout() {
        let request = axum::http::Request::builder()
            .uri("/api/health")
            .body(axum::body::Body::empty())
            .unwrap();
        assert_eq!(resolve_timeout(&request), HEALTH_TIMEOUT_SECS);
    }

    #[test]
    fn other_paths_resolve_to_default_timeout() {
        let request = axum::http::Request::builder()
            .uri("/api/site-config")
            .body(axum::body::Body::empty())
            .unwrap();
        assert_eq!(resolve_timeout(&request), DEFAULT_TIMEOUT_SECS);
    }
}
