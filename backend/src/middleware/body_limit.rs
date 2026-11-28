//! 请求体大小限制中间件。
//!
//! 超限直接拒绝，不读完整请求体。契约 §四：JSON 上限 1 MiB。
//!
//! **multipart 走另一套上限** —— 站点素材接口有自己的 5 MiB 限制（契约 §3.6.1）。
//! 这里不能用 JSON 的 1 MiB 卡它，否则素材永远传不上去。
//! multipart 的实际大小由 service 层在流式落盘时判断。
//!
//! **网盘上传路由再单独放宽** —— 阶段二单文件上限 100 MiB（B-27），
//! 比素材的 8 MiB 大一个数量级。走路径前缀识别，
//! 只放宽这一条路由，其余接口的限制一律不动。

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

/// 网盘上传路由的路径前缀。
///
/// 命中这个前缀的请求用 [`DRIVE_UPLOAD_MAX_BODY_BYTES`]，
/// 其余 multipart 请求仍用 [`MULTIPART_MAX_BODY_BYTES`]。
pub const DRIVE_UPLOAD_PATH_PREFIX: &str = "/api/admin/drive/nodes/";

/// 网盘上传请求体上限。
///
/// 100 MiB 单文件上限（B-27）+ 1 MiB 的 multipart 头部余量。
///
/// 这是**编译期常量** —— 运行时真正的单文件上限由 `DRIVE_UPLOAD_MAX_SIZE`
/// 在 service 层流式判断（`Config::drive_upload_body_limit()`）。
/// 两处必须一致：中间件负责"太离谱就直接拒"，service 负责"精确判定"。
pub const DRIVE_UPLOAD_MAX_BODY_BYTES: usize = 101 * 1024 * 1024;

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
/// 判定顺序：
/// 1. 路径命中网盘上传前缀 → 网盘上传上限（最大）
/// 2. `Content-Type` 是 multipart → 素材 multipart 上限
/// 3. 其余 → JSON 上限
pub fn limit_for(request: &Request) -> usize {
    if is_drive_upload_path(request.uri().path()) {
        return DRIVE_UPLOAD_MAX_BODY_BYTES;
    }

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

/// 判断路径是不是网盘上传路由。
///
/// 形如 `/api/admin/drive/nodes/{id}/upload`。
/// 只认**以 `/upload` 结尾**的 —— 网盘的其他后台接口（改名、移动等）
/// 是 JSON 体，不该跟着放宽。
pub fn is_drive_upload_path(path: &str) -> bool {
    path.starts_with(DRIVE_UPLOAD_PATH_PREFIX) && path.ends_with("/upload")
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

    fn request_with_uri(uri: &str) -> Request {
        Request::builder()
            .uri(uri)
            .header("content-type", "multipart/form-data; boundary=abc")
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

    #[test]
    fn drive_upload_path_uses_the_drive_limit() {
        // 阶段二单文件上限 100 MiB —— 必须比素材的 8 MiB 宽
        let request = request_with_uri("/api/admin/drive/nodes/12/upload");
        assert_eq!(limit_for(&request), DRIVE_UPLOAD_MAX_BODY_BYTES);
        const {
            assert!(DRIVE_UPLOAD_MAX_BODY_BYTES > MULTIPART_MAX_BODY_BYTES);
        }
    }

    #[test]
    fn other_drive_admin_paths_keep_the_default_limits() {
        // 网盘的后台改名 / 移动接口是 JSON 体，不该跟着放宽
        let request = Request::builder()
            .uri("/api/admin/drive/nodes/12")
            .header("content-type", "application/json")
            .body(axum::body::Body::empty())
            .unwrap();
        assert_eq!(limit_for(&request), DEFAULT_MAX_BODY_BYTES);

        let request = Request::builder()
            .uri("/api/admin/drive/nodes/12")
            .header("content-type", "multipart/form-data; boundary=abc")
            .body(axum::body::Body::empty())
            .unwrap();
        assert_eq!(limit_for(&request), MULTIPART_MAX_BODY_BYTES);
    }

    #[test]
    fn drive_upload_path_detection_is_exact() {
        assert!(is_drive_upload_path("/api/admin/drive/nodes/1/upload"));
        assert!(is_drive_upload_path("/api/admin/drive/nodes/999/upload"));

        // 不以 /upload 结尾的不算
        assert!(!is_drive_upload_path("/api/admin/drive/nodes/1"));
        assert!(!is_drive_upload_path("/api/admin/drive/nodes/1/children"));
        // 前缀不对的不算
        assert!(!is_drive_upload_path("/api/admin/site-assets/1/upload"));
        assert!(!is_drive_upload_path("/api/drive/files/1/upload"));
    }
}
