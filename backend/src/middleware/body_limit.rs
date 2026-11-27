//! 请求体大小限制中间件。
//!
//! 超限直接拒绝，不读完整请求体。契约 §四：JSON 上限 1 MiB。
//!
//! **multipart 走另一套上限** —— 站点素材接口有自己的 5 MiB 限制（契约 §3.6.1）。
//! 这里不能用 JSON 的 1 MiB 卡它，否则素材永远传不上去。
//! multipart 的实际大小由 service 层在流式落盘时判断。

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;

use crate::error::{AppError, ErrorCode};

/// 默认请求体上限（1 MiB）。契约 §四。
pub const DEFAULT_MAX_BODY_BYTES: usize = 1024 * 1024;

/// multipart 请求体上限。
///
/// 留出余量给 multipart 的头部开销 —— 真正的素材大小上限由
/// `SITE_ASSET_MAX_SIZE` 在 service 层流式判断。
pub const MULTIPART_MAX_BODY_BYTES: usize = 8 * 1024 * 1024;

/// 处理请求。
///
/// 优先看 `Content-Length`：有就直接判断，省得读 body。
pub async fn handle(request: Request, next: Next) -> Result<Response, AppError> {
    let limit = limit_for(&request);

    if let Some(len) = content_length(&request) {
        if exceeds_limit(len, limit) {
            return Err(AppError::business(ErrorCode::PayloadTooLarge));
        }
    }

    Ok(next.run(request).await)
}

/// 这条请求该用哪个上限。
///
/// 按 `Content-Type` 判断：multipart 用宽松上限，其余一律按 JSON 上限。
pub fn limit_for(request: &Request) -> usize {
    let is_multipart = request
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.to_ascii_lowercase().starts_with("multipart/"))
        .unwrap_or(false);

    if is_multipart {
        MULTIPART_MAX_BODY_BYTES
    } else {
        DEFAULT_MAX_BODY_BYTES
    }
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

    fn request_with_content_type(content_type: &str) -> Request {
        Request::builder()
            .uri("/api/test")
            .header("content-type", content_type)
            .body(axum::body::Body::empty())
            .unwrap()
    }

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

    #[test]
    fn json_requests_use_the_json_limit() {
        let request = request_with_content_type("application/json");
        assert_eq!(limit_for(&request), DEFAULT_MAX_BODY_BYTES);
    }

    #[test]
    fn multipart_requests_use_the_multipart_limit() {
        let request = request_with_content_type("multipart/form-data; boundary=abc");
        assert_eq!(limit_for(&request), MULTIPART_MAX_BODY_BYTES);
    }

    #[test]
    fn multipart_limit_is_larger_than_json_limit() {
        // 素材接口要能传 5 MiB 的图，JSON 的 1 MiB 会把它卡死。
        // 这两条是编译期常量，用 const 块在编译时就锁住。
        const {
            assert!(MULTIPART_MAX_BODY_BYTES > DEFAULT_MAX_BODY_BYTES);
            assert!(MULTIPART_MAX_BODY_BYTES >= 5 * 1024 * 1024);
        }
    }

    #[test]
    fn requests_without_content_type_use_the_json_limit() {
        let request = Request::builder()
            .uri("/api/test")
            .body(axum::body::Body::empty())
            .unwrap();
        assert_eq!(limit_for(&request), DEFAULT_MAX_BODY_BYTES);
    }
}
