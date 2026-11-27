//! 请求 ID 中间件。
//!
//! 每个请求生成或透传 `X-Request-Id`，写进请求扩展供后续中间件与 handler 使用，
//! 并回写到响应头。失败时还会出现在响应体的 `request_id` 字段。

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;

/// 请求扩展里存放请求 ID 的键。
///
/// 用 `String` 而非 `&'static str`：请求 ID 每次请求都不同，
/// 借用静态内存会随着请求数持续泄漏。
#[derive(Clone, Debug)]
pub struct RequestId(pub String);

/// 生成一个请求 ID。优先复用上游传来的（网关/负载均衡可能已经生成过）。
fn resolve_request_id(header_value: Option<&str>) -> String {
    match header_value {
        Some(v) if is_valid_request_id(v) => v.to_string(),
        _ => uuid::Uuid::new_v4().to_string(),
    }
}

/// 校验请求 ID 格式。
///
/// 上游传的值会进日志和响应头，必须限制字符集与长度，防止日志注入和响应头污染。
fn is_valid_request_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// 处理请求。
pub async fn handle(mut request: Request, next: Next) -> Response {
    let incoming = request
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);

    let request_id = resolve_request_id(incoming.as_deref());
    request
        .extensions_mut()
        .insert(RequestId(request_id.clone()));

    let mut response = next.run(request).await;

    if let Ok(value) = axum::http::HeaderValue::from_str(&request_id) {
        response.headers_mut().insert("x-request-id", value);
    }

    response
}

/// 从请求扩展中取出请求 ID。
pub fn extract_request_id(request: &Request) -> Option<&str> {
    request
        .extensions()
        .get::<RequestId>()
        .map(|id| id.0.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_request_id_when_absent() {
        let id = resolve_request_id(None);
        assert_eq!(id.len(), 36);
    }

    #[test]
    fn passes_through_valid_request_id() {
        let id = resolve_request_id(Some("abc-123_XYZ"));
        assert_eq!(id, "abc-123_XYZ");
    }

    #[test]
    fn rejects_malicious_request_id() {
        // 含换行的值不能进日志与响应头
        assert!(!is_valid_request_id("abc\r\nX-Injected: 1"));
        assert!(!is_valid_request_id("abc def"));
        assert!(!is_valid_request_id(""));
        assert!(!is_valid_request_id(&"a".repeat(65)));
    }

    #[test]
    fn malformed_request_id_is_replaced() {
        let id = resolve_request_id(Some("bad id with spaces"));
        assert!(is_valid_request_id(&id));
        assert_ne!(id, "bad id with spaces");
    }

    #[test]
    fn valid_request_id_allows_common_chars() {
        assert!(is_valid_request_id("01JB8XK3M7QWERTY1234567890"));
        assert!(is_valid_request_id("req_1-2"));
    }
}
