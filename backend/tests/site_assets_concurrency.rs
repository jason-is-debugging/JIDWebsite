//! 并发上传的回归测试。
//!
//! **背景**：早期实现把所有上传的临时文件都写进同一个固定名 `upload.tmp`。
//! 并发上传时后到的请求会把前一个的临时文件顶掉，前一个 `rename` 时
//! 文件已经不在，返回 `500 重命名素材文件失败`。
//!
//! 实测（修复前）：串行 10 次 10/10 成功；并发 5 次 1/5 成功；
//! 并发 40 次 1/40 成功。
//!
//! 这些测试要能挡住那个缺陷 —— 固定临时名时必失败。

mod common;

use std::collections::HashSet;
use std::path::Path;

use common::*;
use tower::ServiceExt;

/// 并发上传 N 个文件，全部应当成功，且磁盘上有 N 个**不同**的素材文件。
///
/// 用真实并发（`tokio::spawn` 同时发起），不是串行循环 ——
/// 串行永远撞不上。
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_uploads_all_succeed() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    const N: usize = 40;

    // 每个请求用不同的文件名（服务端会丢弃，但内容带上序号便于排查）。
    let mut handles = Vec::with_capacity(N);
    for i in 0..N {
        let app = app.clone();
        let token = token.clone();
        handles.push(tokio::spawn(async move {
            post_multipart(
                &app,
                "/api/admin/site-assets",
                Some(&token),
                &format!("concurrent-{i}.png"),
                &tiny_png(),
                "image/png",
            )
            .await
        }));
    }

    let mut succeeded = 0usize;
    let mut filenames = Vec::with_capacity(N);

    for (i, handle) in handles.into_iter().enumerate() {
        let resp = handle.await.expect("任务不该 panic");

        assert_eq!(
            resp.status,
            axum::http::StatusCode::OK,
            "第 {i} 个并发上传失败：{} —— {}",
            resp.code(),
            resp.message()
        );

        succeeded += 1;
        filenames.push(resp.data_str("filename"));
    }

    assert_eq!(succeeded, N, "全部 {N} 个并发上传都应当成功");

    // 每个文件的名字都必须不同 —— 固定临时名时这里会撞。
    let unique: HashSet<&String> = filenames.iter().collect();
    assert_eq!(
        unique.len(),
        N,
        "落盘文件名应当互不相同，实际只有 {} 个：{filenames:?}",
        unique.len()
    );

    // 磁盘上确实有 N 个素材文件。
    let site_root = app.storage_dir.join("site");
    assert_eq!(count_files(&site_root), N, "磁盘上应当有 {N} 个素材文件");

    // 一个临时文件都不该留下。
    assert_eq!(
        count_temp_files(&site_root),
        0,
        "不该留下临时文件：{:?}",
        list_temp_files(&site_root)
    );
}

/// 10 个并发上传 —— 回归测试的最小规模版本。
///
/// 规模大一点是为了让"撞车"更可能发生：固定临时名时，
/// 40 次并发只有 1 次能成功，10 次也基本全挂。
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ten_concurrent_uploads_all_succeed() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    const N: usize = 10;

    let mut handles = Vec::with_capacity(N);
    for i in 0..N {
        let app = app.clone();
        let token = token.clone();
        handles.push(tokio::spawn(async move {
            post_multipart(
                &app,
                "/api/admin/site-assets",
                Some(&token),
                &format!("t{i}.png"),
                &tiny_png(),
                "image/png",
            )
            .await
        }));
    }

    let mut ok = 0usize;
    for handle in handles {
        let resp = handle.await.expect("任务不该 panic");
        if resp.status == axum::http::StatusCode::OK {
            ok += 1;
        }
    }

    assert_eq!(ok, N, "{N} 个并发上传应当全部成功，实际成功 {ok} 个");
}

/// 上传失败后不留孤儿临时文件。
///
/// 覆盖三种失败路径：
/// 1. 内容不是图片（嗅探失败，在写文件之前就返回）
/// 2. 内容超限（写了一半才中止）
/// 3. 缺文件字段（压根没进落盘逻辑）
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn failed_uploads_leave_no_temp_files() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    // 1. 嗅探失败
    let resp = post_multipart(
        &app,
        "/api/admin/site-assets",
        Some(&token),
        "not-image.png",
        b"<html>not an image</html>",
        "image/png",
    )
    .await;
    assert_eq!(resp.status, axum::http::StatusCode::UNPROCESSABLE_ENTITY);

    // 2. 超限（写了一半才中止 —— 最容易留垃圾的路径）
    let mut big = tiny_png();
    big.extend_from_slice(&[0u8; 6 * 1024 * 1024]);
    let resp = post_multipart(
        &app,
        "/api/admin/site-assets",
        Some(&token),
        "big.png",
        &big,
        "image/png",
    )
    .await;
    assert_eq!(resp.status, axum::http::StatusCode::PAYLOAD_TOO_LARGE);

    // 3. 缺文件字段
    let boundary = "----jidtestboundary1234";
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
        .body(axum::body::Body::from(format!("--{boundary}--\r\n")))
        .unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), axum::http::StatusCode::BAD_REQUEST);

    // 一个临时文件都不该留下。
    let site_root = app.storage_dir.join("site");
    let temps = list_temp_files(&site_root);
    assert!(
        temps.is_empty(),
        "上传失败后不该留下临时文件，实际有：{temps:?}"
    );

    // 也不该留下半截的正式文件。
    assert_eq!(count_files(&site_root), 0, "上传失败后不该留下任何文件");
}

/// 并发上传里混进失败的请求，成功的那些不该受影响，也不该留下垃圾。
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_mixed_success_and_failure_leaves_no_debris() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    const N: usize = 12;

    let mut handles = Vec::with_capacity(N);
    for i in 0..N {
        let app = app.clone();
        let token = token.clone();
        handles.push(tokio::spawn(async move {
            // 一半成功一半失败。
            let good = i % 2 == 0;
            let content = if good {
                tiny_png()
            } else {
                b"not an image at all".to_vec()
            };

            let resp = post_multipart(
                &app,
                "/api/admin/site-assets",
                Some(&token),
                &format!("mixed-{i}.png"),
                &content,
                "image/png",
            )
            .await;

            (good, resp.status == axum::http::StatusCode::OK)
        }));
    }

    let mut expected_ok = 0usize;
    let mut actual_ok = 0usize;

    for handle in handles {
        let (good, ok) = handle.await.expect("任务不该 panic");
        if good {
            expected_ok += 1;
        }
        if ok {
            actual_ok += 1;
        }
    }

    assert_eq!(actual_ok, expected_ok, "成功的请求数应当符合预期");

    let site_root = app.storage_dir.join("site");
    assert_eq!(
        count_files(&site_root),
        expected_ok,
        "磁盘上应当只有成功的那些文件"
    );
    assert_eq!(
        count_temp_files(&site_root),
        0,
        "不该留下临时文件：{:?}",
        list_temp_files(&site_root)
    );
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

/// 列出目录下的临时文件（`.tmp` 后缀）。
fn list_temp_files(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(list_temp_files(&path));
        } else if path.extension().and_then(|e| e.to_str()) == Some("tmp") {
            out.push(path.display().to_string());
        }
    }
    out
}

/// 数一数有多少个临时文件。
fn count_temp_files(dir: &Path) -> usize {
    list_temp_files(dir).len()
}
