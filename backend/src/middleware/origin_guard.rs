//! 写操作来源校验中间件（CSRF 防护）。
//!
//! 因为会话走 Cookie 通道，浏览器会自动带上 Cookie，
//! 所以所有写操作必须校验 `Origin` / `Referer` 是否在白名单内。
//!
//! `GET` / `HEAD` / `OPTIONS` 不校验 —— 它们不该有副作用。

use axum::extract::{Request, State};
use axum::http::{HeaderMap, Method};
use axum::middleware::Next;
use axum::response::Response;

use crate::error::{AppError, ErrorCode};
use crate::state::AppState;

/// 处理请求。
pub async fn handle(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    if !is_write_method(request.method()) {
        return Ok(next.run(request).await);
    }

    let allowed = state.config().allowed_origins.clone();
    if is_origin_allowed(request.headers(), &allowed) {
        return Ok(next.run(request).await);
    }

    Err(AppError::business(ErrorCode::CsrfRejected))
}

/// 判断是不是会改数据的请求方法。
pub fn is_write_method(method: &Method) -> bool {
    matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    )
}

/// 判断 `Origin` 或 `Referer` 是否在白名单内。
///
/// `Origin` 优先；没有 `Origin` 时退回 `Referer`（部分老浏览器不带 Origin）。
/// 两者都没有时拒绝。
pub fn is_origin_allowed(headers: &HeaderMap, allowed_origins: &[String]) -> bool {
    let candidates: Vec<&str> = allowed_origins
        .iter()
        .map(|o| o.trim_end_matches('/'))
        .collect();

    if let Some(origin) = headers.get("origin").and_then(|v| v.to_str().ok()) {
        let origin = origin.trim_end_matches('/');
        return candidates.iter().any(|allowed| *allowed == origin);
    }

    if let Some(referer) = headers.get("referer").and_then(|v| v.to_str().ok()) {
        // Referer 是完整 URL，取它的 origin 部分再比。
        if let Some(origin) = extract_origin(referer) {
            let origin = origin.trim_end_matches('/');
            return candidates.iter().any(|allowed| *allowed == origin);
        }
    }

    false
}

/// 从 URL 里取出 origin 部分（scheme://host[:port]）。
pub fn extract_origin(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let host = rest.split('/').next()?;
    if host.is_empty() {
        return None;
    }
    Some(format!("{scheme}://{host}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn headers_with(origin: Option<&str>, referer: Option<&str>) -> HeaderMap {
        let mut headers = HeaderMap::new();
        if let Some(o) = origin {
            headers.insert("origin", HeaderValue::from_str(o).unwrap());
        }
        if let Some(r) = referer {
            headers.insert("referer", HeaderValue::from_str(r).unwrap());
        }
        headers
    }

    fn allowed(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn exact_origin_is_allowed() {
        let h = headers_with(Some("http://localhost:5173"), None);
        assert!(is_origin_allowed(&h, &allowed(&["http://localhost:5173"])));
    }

    #[test]
    fn trailing_slash_is_tolerated() {
        let h = headers_with(Some("http://localhost:5173/"), None);
        assert!(is_origin_allowed(&h, &allowed(&["http://localhost:5173"])));
        let h2 = headers_with(Some("http://localhost:5173"), None);
        assert!(is_origin_allowed(&h2, &allowed(&["http://localhost:5173/"])));
    }

    #[test]
    fn different_origin_is_rejected() {
        let h = headers_with(Some("http://evil.example.com"), None);
        assert!(!is_origin_allowed(&h, &allowed(&["http://localhost:5173"])));
    }

    #[test]
    fn any_origin_in_whitelist_is_allowed() {
        let h = headers_with(Some("http://localhost:5174"), None);
        assert!(is_origin_allowed(
            &h,
            &allowed(&["http://localhost:5173", "http://localhost:5174"])
        ));
    }

    #[test]
    fn missing_origin_and_referer_is_rejected() {
        let h = headers_with(None, None);
        assert!(!is_origin_allowed(&h, &allowed(&["http://localhost:5173"])));
    }

    #[test]
    fn referer_is_used_when_origin_absent() {
        let h = headers_with(None, Some("http://localhost:5173/admin/login"));
        assert!(is_origin_allowed(&h, &allowed(&["http://localhost:5173"])));
    }

    #[test]
    fn referer_from_other_host_is_rejected() {
        let h = headers_with(None, Some("http://evil.example.com/admin/login"));
        assert!(!is_origin_allowed(&h, &allowed(&["http://localhost:5173"])));
    }

    #[test]
    fn extract_origin_strips_path() {
        assert_eq!(
            extract_origin("http://localhost:5173/admin/site-config"),
            Some("http://localhost:5173".to_string())
        );
    }

    #[test]
    fn extract_origin_rejects_garbage() {
        assert_eq!(extract_origin("not-a-url"), None);
        assert_eq!(extract_origin("http://"), None);
    }

    #[test]
    fn write_methods_are_detected() {
        assert!(is_write_method(&Method::POST));
        assert!(is_write_method(&Method::PUT));
        assert!(is_write_method(&Method::DELETE));
        assert!(!is_write_method(&Method::GET));
        assert!(!is_write_method(&Method::HEAD));
    }

    // ---- 以下为后端测试开发补充的分支覆盖 ----

    #[test]
    fn patch_method_is_treated_as_write() {
        assert!(is_write_method(&Method::PATCH));
    }

    #[test]
    fn options_method_is_not_a_write() {
        // OPTIONS 是 CORS 预检，必须放行
        assert!(!is_write_method(&Method::OPTIONS));
    }

    #[test]
    fn origin_takes_priority_over_referer() {
        // Origin 合法即通过，不看 Referer —— 即使 Referer 指向别的站
        let h = headers_with(
            Some("http://localhost:5173"),
            Some("http://evil.example.com/x"),
        );
        assert!(is_origin_allowed(&h, &allowed(&["http://localhost:5173"])));
    }

    #[test]
    fn foreign_origin_is_rejected_even_with_legal_referer() {
        // Origin 非法即拒绝，不回退看 Referer
        let h = headers_with(
            Some("http://evil.example.com"),
            Some("http://localhost:5173/x"),
        );
        assert!(!is_origin_allowed(&h, &allowed(&["http://localhost:5173"])));
    }

    #[test]
    fn referer_with_port_is_matched_against_origin_with_port() {
        let h = headers_with(None, Some("http://localhost:5173/admin"));
        assert!(is_origin_allowed(&h, &allowed(&["http://localhost:5173"])));
    }

    #[test]
    fn referer_without_scheme_is_rejected() {
        let h = headers_with(None, Some("localhost:5173/admin"));
        assert!(!is_origin_allowed(&h, &allowed(&["http://localhost:5173"])));
    }

    #[test]
    fn referer_with_no_path_is_accepted() {
        let h = headers_with(None, Some("http://localhost:5173"));
        assert!(is_origin_allowed(&h, &allowed(&["http://localhost:5173"])));
    }

    #[test]
    fn empty_allowed_origins_rejects_everything() {
        let h = headers_with(Some("http://localhost:5173"), None);
        assert!(!is_origin_allowed(&h, &[]));
    }

    #[test]
    fn subdomain_is_not_treated_as_same_origin() {
        // `evil.localhost:5173` 与 `localhost:5173` 不是同一个源
        let h = headers_with(Some("http://evil.localhost:5173"), None);
        assert!(!is_origin_allowed(&h, &allowed(&["http://localhost:5173"])));
    }

    #[test]
    fn http_origin_does_not_match_https_whitelist() {
        let h = headers_with(Some("http://localhost:5173"), None);
        assert!(!is_origin_allowed(&h, &allowed(&["https://localhost:5173"])));
    }

    #[test]
    fn extract_origin_handles_port_and_https() {
        assert_eq!(
            extract_origin("https://jid.example.com:8443/a/b"),
            Some("https://jid.example.com:8443".to_string())
        );
    }

    #[test]
    fn extract_origin_rejects_url_without_host() {
        assert_eq!(extract_origin("http:///path"), None);
    }
}
