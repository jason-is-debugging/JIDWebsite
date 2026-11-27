//! 站点素材接口的集成测试。
//!
//! 覆盖契约 §3.6 的正常路径与错误路径，以及权限测试：
//! 游客调用上传接口被拒。

mod common;

use common::*;
use std::path::Path;
use tower::ServiceExt;

/// 上传成功后返回的素材 URL。
async fn upload_png(app: &TestApp, token: &str) -> String {
    let resp = post_multipart(
        app,
        "/api/admin/site-assets",
        Some(token),
        "avatar.png",
        &tiny_png(),
        "image/png",
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::OK);
    resp.data_str("url")
}

/// 上传成功返回正确的元数据。
#[tokio::test]
async fn upload_returns_asset_metadata() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = post_multipart(
        &app,
        "/api/admin/site-assets",
        Some(&token),
        "avatar.png",
        &tiny_png(),
        "image/png",
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::OK);
    assert_eq!(resp.code(), 0);

    let url = resp.data_str("url");
    // 站内相对路径，以 /api/site-assets/ 开头
    assert!(
        url.starts_with("/api/site-assets/"),
        "url 应当是站内相对路径，实际：{url}"
    );

    let path = resp.data_str("path");
    assert_eq!(url, format!("/api/site-assets/{path}"));

    let filename = resp.data_str("filename");
    // 文件名是服务端生成的：sa_ + 16 hex + .png
    assert!(
        filename.starts_with("sa_") && filename.ends_with(".png"),
        "文件名应当是服务端生成的形态，实际：{filename}"
    );
    // 路径的最后一段就是文件名
    assert!(path.ends_with(&filename));

    assert_eq!(resp.data_str("mime"), "image/png");
    assert_eq!(resp.data_i64("size"), tiny_png().len() as i64);
}

/// 原始文件名被丢弃 —— 不出现在响应里，落盘用的是服务端生成的名字。
#[tokio::test]
async fn original_filename_is_discarded() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = post_multipart(
        &app,
        "/api/admin/site-assets",
        Some(&token),
        "../../evil-name.png",
        &tiny_png(),
        "image/png",
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::OK);

    let filename = resp.data_str("filename");
    assert!(
        !filename.contains("evil"),
        "原始文件名不该出现在落盘文件名里，实际：{filename}"
    );
    assert!(!filename.contains(".."));

    // 响应体里也不该回显原始文件名
    let raw = serde_json::to_string(&resp.body).unwrap();
    assert!(
        !raw.contains("evil-name"),
        "原始文件名不该被回显，响应：{raw}"
    );
}

/// 上传后文件真的落盘了，且在按日期分好的目录里。
#[tokio::test]
async fn uploaded_file_is_stored_under_date_directories() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let url = upload_png(&app, &token).await;
    let path = url.trim_start_matches("/api/site-assets/");

    let full = app.storage_dir.join("site").join(path);
    assert!(full.exists(), "文件应当落盘在 {}", full.display());

    // 落盘内容与上传内容一致
    let content = std::fs::read(&full).expect("应当能读回落盘文件");
    assert_eq!(content, tiny_png());
}

/// 游客调用上传接口被拒。
#[tokio::test]
async fn guest_cannot_upload() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    let resp = post_multipart(
        &app,
        "/api/admin/site-assets",
        None,
        "avatar.png",
        &tiny_png(),
        "image/png",
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
    assert_eq!(resp.code(), 20001);
}

/// 缺文件字段返回 10001。
#[tokio::test]
async fn missing_file_field_returns_param_missing() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    // 构造一个没有 `file` 字段的 multipart
    let boundary = "----jidtestboundary1234";
    let body = format!("--{boundary}--\r\n");

    let request = axum::http::Request::builder()
        .method("POST")
        .uri("/api/admin/site-assets")
        .header("host", "localhost")
        .header("origin", TEST_ORIGIN)
        .header("authorization", format!("Bearer {token}"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(axum::body::Body::from(body))
        .unwrap();

    let response = app.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), axum::http::StatusCode::BAD_REQUEST);

    let bytes = http_body_util::BodyExt::collect(response.into_body())
        .await
        .unwrap()
        .to_bytes();
    let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["code"], 10001);
}

/// 非图片内容被拒 —— 服务端嗅探文件头，不信客户端说的 MIME。
#[tokio::test]
async fn non_image_content_is_rejected() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = post_multipart(
        &app,
        "/api/admin/site-assets",
        Some(&token),
        "evil.png",
        b"<html><script>alert(1)</script></html>",
        "image/png",
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(resp.code(), 10003);
    assert_eq!(resp.message(), "文件不是有效的图片");
}

/// 客户端谎报 MIME 也不能绕过 —— 嗅探只看文件头。
#[tokio::test]
async fn client_lying_about_mime_is_detected() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    // 声称自己是 image/png，实际是 JPEG 头 —— 应当被识别为 JPEG
    let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0];
    jpeg.extend_from_slice(&[0u8; 64]);

    let resp = post_multipart(
        &app,
        "/api/admin/site-assets",
        Some(&token),
        "x.png",
        &jpeg,
        "image/png",
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::OK);
    // 扩展名由服务端判定，不是客户端说的 png
    assert_eq!(resp.data_str("mime"), "image/jpeg");
    assert!(resp.data_str("filename").ends_with(".jpg"));
}

/// 读取接口是公开的 —— 游客也能拿到图片。
#[tokio::test]
async fn guest_can_read_asset() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let url = upload_png(&app, &token).await;

    let (status, headers, bytes) = get_bytes(&app, &url).await;
    assert_eq!(status, axum::http::StatusCode::OK);
    assert_eq!(bytes, tiny_png());
    assert_eq!(
        headers.get("content-type").and_then(|v| v.to_str().ok()),
        Some("image/png")
    );
    // 文件名含随机 id，可以长期缓存
    assert_eq!(
        headers.get("cache-control").and_then(|v| v.to_str().ok()),
        Some("public, max-age=31536000, immutable")
    );
}

/// 读取响应不是 JSON 包装 —— 直接是二进制。
#[tokio::test]
async fn read_response_is_not_json_wrapped() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let url = upload_png(&app, &token).await;
    let (_, _, bytes) = get_bytes(&app, &url).await;

    // 能当 JSON 解析就说明被包装了 —— 不该发生
    assert!(
        serde_json::from_slice::<serde_json::Value>(&bytes).is_err(),
        "读取响应不该是 JSON 包装"
    );
}

/// 路径穿越被拒 —— 返回 404 而不是 403。
#[tokio::test]
async fn path_traversal_is_rejected_with_404() {
    let app = create_test_app().await;

    for path in [
        "/api/site-assets/../../etc/passwd",
        "/api/site-assets/2026/11/27/../../../../etc/passwd",
        "/api/site-assets/%2e%2e%2f%2e%2e%2fetc%2fpasswd",
    ] {
        let (status, _, _) = get_bytes(&app, path).await;
        assert_eq!(
            status,
            axum::http::StatusCode::NOT_FOUND,
            "路径穿越应当返回 404：{path}"
        );
    }
}

/// 不存在的素材返回 404。
#[tokio::test]
async fn missing_asset_returns_404() {
    let app = create_test_app().await;

    let (status, _, _) =
        get_bytes(&app, "/api/site-assets/2026/11/27/sa_0123456789abcdef.png").await;
    assert_eq!(status, axum::http::StatusCode::NOT_FOUND);
}

/// 非服务端生成的文件名被拒 —— 防止读任意文件。
#[tokio::test]
async fn non_generated_filename_is_rejected() {
    let app = create_test_app().await;

    for path in [
        "/api/site-assets/2026/11/27/passwd",
        "/api/site-assets/etc/passwd",
        "/api/site-assets/2026/11/27/sa_short.png",
    ] {
        let (status, _, _) = get_bytes(&app, path).await;
        assert_eq!(
            status,
            axum::http::StatusCode::NOT_FOUND,
            "不合规的文件名应当返回 404：{path}"
        );
    }
}

/// 上传受 CSRF 校验约束。
#[tokio::test]
async fn upload_without_origin_is_rejected() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let boundary = "----jidtestboundary1234";
    let mut body: Vec<u8> = Vec::new();
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        b"Content-Disposition: form-data; name=\"file\"; filename=\"a.png\"\r\n",
    );
    body.extend_from_slice(b"Content-Type: image/png\r\n\r\n");
    body.extend_from_slice(&tiny_png());
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    // 故意不带 Origin
    let request = axum::http::Request::builder()
        .method("POST")
        .uri("/api/admin/site-assets")
        .header("host", "localhost")
        .header("authorization", format!("Bearer {token}"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(axum::body::Body::from(body))
        .unwrap();

    let response = app.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), axum::http::StatusCode::BAD_REQUEST);

    let bytes = http_body_util::BodyExt::collect(response.into_body())
        .await
        .unwrap()
        .to_bytes();
    let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["code"], 10004);
}

/// 超大文件被拒，且不留半截文件。
#[tokio::test]
async fn oversized_upload_is_rejected_and_cleaned_up() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    // PNG 头 + 6 MiB 填充，超过 5 MiB 上限
    let mut content = tiny_png();
    content.extend_from_slice(&[0u8; 6 * 1024 * 1024]);

    let resp = post_multipart(
        &app,
        "/api/admin/site-assets",
        Some(&token),
        "big.png",
        &content,
        "image/png",
    )
    .await;

    assert_eq!(
        resp.status,
        axum::http::StatusCode::PAYLOAD_TOO_LARGE,
        "实际错误码 {}：{}",
        resp.code(),
        resp.message()
    );
    assert_eq!(resp.code(), 10005);

    // 不该留下半截文件
    let site_root = app.storage_dir.join("site");
    if site_root.exists() {
        assert!(count_files(&site_root) == 0, "上传失败后不该留下文件");
    }
}

/// 数一数目录下有多少个文件。
fn count_files(dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };

    let mut total = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            total += count_files(&path);
        } else {
            total += 1;
        }
    }
    total
}

/// 上传返回真实的像素宽高。
///
/// 契约 §3.6.1 的响应示例就是 `"width": 512, "height": 512` ——
/// 宽高必须是真实探测出来的值，不是恒为 null。
#[tokio::test]
async fn upload_returns_real_pixel_dimensions() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = post_multipart(
        &app,
        "/api/admin/site-assets",
        Some(&token),
        "logo.png",
        &png_with_dimensions(512, 256),
        "image/png",
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::OK);
    assert_eq!(resp.data().get("width").and_then(|v| v.as_i64()), Some(512));
    assert_eq!(
        resp.data().get("height").and_then(|v| v.as_i64()),
        Some(256)
    );
}

/// 1×1 的最小 PNG 也能报出宽高。
#[tokio::test]
async fn upload_of_tiny_png_reports_dimensions() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = post_multipart(
        &app,
        "/api/admin/site-assets",
        Some(&token),
        "tiny.png",
        &tiny_png(),
        "image/png",
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::OK);
    assert_eq!(resp.data().get("width").and_then(|v| v.as_i64()), Some(1));
    assert_eq!(resp.data().get("height").and_then(|v| v.as_i64()), Some(1));
}

/// 超过像素上限的图片被拒 —— 这道防护曾经只声明不生效。
///
/// 构造方式：只改 PNG 头里的 IHDR 宽高，不生成真实像素 ——
/// 服务端读的是**头部声明的尺寸**，不解码，所以几十字节就够了。
#[tokio::test]
async fn oversized_pixel_dimensions_are_rejected() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = post_multipart(
        &app,
        "/api/admin/site-assets",
        Some(&token),
        "bomb.png",
        &png_with_dimensions(20000, 20000),
        "image/png",
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(resp.code(), 10003);
    assert!(
        resp.message().contains("4096"),
        "错误文案应当说明像素上限，实际：{}",
        resp.message()
    );

    // 被拒后不该留下文件
    let site_root = app.storage_dir.join("site");
    if site_root.exists() {
        assert_eq!(count_files(&site_root), 0, "上传失败后不该留下文件");
    }
}

/// 只有一边超限也要拒 —— 宽高是独立判定的。
#[tokio::test]
async fn dimension_limit_applies_to_width_and_height_alike() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    // 宽超限
    let resp = post_multipart(
        &app,
        "/api/admin/site-assets",
        Some(&token),
        "wide.png",
        &png_with_dimensions(5000, 100),
        "image/png",
    )
    .await;
    assert_eq!(resp.code(), 10003, "宽超限应当被拒");

    // 高超限
    let resp = post_multipart(
        &app,
        "/api/admin/site-assets",
        Some(&token),
        "tall.png",
        &png_with_dimensions(100, 5000),
        "image/png",
    )
    .await;
    assert_eq!(resp.code(), 10003, "高超限应当被拒");
}

/// 恰好等于上限的图片放行 —— 边界内侧。
#[tokio::test]
async fn dimensions_exactly_at_limit_are_accepted() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = post_multipart(
        &app,
        "/api/admin/site-assets",
        Some(&token),
        "edge.png",
        &png_with_dimensions(4096, 4096),
        "image/png",
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::OK);
    assert_eq!(
        resp.data().get("width").and_then(|v| v.as_i64()),
        Some(4096)
    );
}
