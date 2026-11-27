//! 请求体大小限制中间件。
//!
//! 超限直接拒绝，不读完整请求体。契约 §四：JSON 上限 1 MiB。

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;

use crate::error::{AppError, ErrorCode};

/// 默认请求体上限（1 MiB）。
pub const DEFAULT_MAX_BODY_BYTES: usize = 1024 * 1024;

/// 处理请求。
///
/// 优先看 `Content-Length`：有就直接判断，省得读 body。
pub async fn handle(request: Request, next: Next) -> Result<Response, AppError> {
    if let Some(len) = content_length(&request) {
        if exceeds_limit(len, DEFAULT_MAX_BODY_BYTES) {
            return Err(AppError::business(ErrorCode::PayloadTooLarge));
        }
    }

    Ok(next.run(request).await)
}

/// 取 `Content-Length`。非 ASCII 或缺失时返回 `None`。
fn content_length(request: &Request) -> Option<usize> {
    request
        .headers()
        .get(axum::http::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<usize>().ok())
}

/// 判断某个长度是否超过上限。抽出来便于单测。
pub fn exceeds_limit(len: usize, max_bytes: usize) -> bool {
    len > max_bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limit_boundary_is_inclusive() {
        // 等于上限应当放行
        assert!(!exceeds_limit(100, 100));
        assert!(exceeds_limit(101, 100));
    }

    #[test]
    fn zero_length_body_passes() {
        assert!(!exceeds_limit(0, 1024));
    }

    #[test]
    fn default_limit_is_one_mib() {
        assert_eq!(DEFAULT_MAX_BODY_BYTES, 1024 * 1024);
    }
}
