//! 阶段四系统集成的集成测试与权限测试。
//!
//! 覆盖：H 首页聚合、R 媒体引用、N 网盘交互、P 本地 MD 推送、O SEO 与巡检。
//! 每个敏感接口都测游客 / 管理员两种视角。

mod common;

use common::{
    create_test_app, delete_with_token, get, get_bytes, get_with_token, post_json,
    post_json_with_token, post_multipart, post_with_token, put_json, put_with_token, seed_articles,
    seed_drive_file, seed_drive_tree, setup_admin, TestApp,
};
use serde_json::{json, Value};
use sqlx::Row;
use tower::ServiceExt;

/// 发布站点配置（首页条数与显隐）。
async fn publish_site_config(app: &TestApp, token: &str, home: Value) {
    let mut body = json!({
        "site_name": "JID",
        "home": home,
    });
    if let Some(obj) = body.as_object_mut() {
        obj.insert("social_links".into(), json!([]));
    }
    let resp = put_with_token(app, "/api/admin/site-config", token, &body).await;
    assert_eq!(resp.code(), 0, "保存草稿失败: {}", resp.message());
    let resp = post_with_token(app, "/api/admin/site-config/publish", token).await;
    assert_eq!(resp.code(), 0, "发布配置失败: {}", resp.message());
}

// ==================== H 系列：首页聚合 ====================

#[tokio::test]
async fn home_overview_respects_config_and_hides_private_content() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;
    seed_drive_tree(&app).await;
    std::fs::write(app.storage_dir.join("drive/media/a.png"), b"png").unwrap();
    seed_articles(
        &app,
        &[
            common::SeedArticle::new(1, "Public Post", "public-post", "public")
                .with_top()
                .with_published_at(Some("2026-01-01T00:00:00Z")),
            common::SeedArticle::new(2, "Newer Post", "newer-post", "public")
                .with_published_at(Some("2026-02-01T00:00:00Z")),
            common::SeedArticle::new(3, "Draft Post", "draft-post", "draft"),
        ],
    )
    .await;

    publish_site_config(
        &app,
        &token,
        json!({"show_blog": true, "show_drive": true, "blog_count": 5, "drive_count": 10}),
    )
    .await;

    let resp = get(&app, "/api/home/overview").await;
    let data = resp.expect_ok();

    let blog = data["blog"].as_object().expect("blog 区块");
    assert_eq!(blog["visible"], true);
    let titles: Vec<&str> = blog["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["title"].as_str().unwrap())
        .collect();
    assert_eq!(
        titles,
        vec!["Public Post", "Newer Post"],
        "置顶优先且过滤草稿"
    );
    assert!(blog["error"].is_null());

    let files = data["drive"]["items"].as_array().expect("drive items");
    let ids: Vec<i64> = files.iter().map(|f| f["id"].as_i64().unwrap()).collect();
    assert!(ids.contains(&common::drive_ids::A_PNG), "公开文件应出现");
    assert!(
        !ids.contains(&common::drive_ids::C_PNG),
        "被私有父级阻断的文件不该出现"
    );
    assert!(
        !ids.contains(&common::drive_ids::D_PNG),
        "被私有祖父阻断的文件不该出现"
    );
}

#[tokio::test]
async fn home_blocks_respect_visibility_config() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;
    publish_site_config(
        &app,
        &token,
        json!({"show_blog": false, "show_drive": true, "blog_count": 5, "drive_count": 2}),
    )
    .await;

    let resp = get(&app, "/api/home/overview").await;
    let data = resp.expect_ok();
    assert_eq!(data["blog"]["visible"], false);
    assert!(data["blog"]["items"].as_array().unwrap().is_empty());
    assert_eq!(data["drive"]["visible"], true);
}

#[tokio::test]
async fn home_independent_blocks_both_work() {
    let app = create_test_app().await;
    let blog = get(&app, "/api/home/articles").await;
    assert_eq!(blog.code(), 0);
    let files = get(&app, "/api/home/files").await;
    assert_eq!(files.code(), 0);
}

// ==================== R 系列：媒体引用 ====================

#[tokio::test]
async fn article_save_creates_media_refs_and_delete_protects_file() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;
    seed_drive_tree(&app).await;

    let article = post_json_with_token(
        &app,
        "/api/admin/blog/articles",
        &json!({
            "title": "引用图片的文章",
            "slug": "media-ref-post",
            "content_md": "![pic](/api/drive/file/12/content) [dl](/api/drive/files/13/download)",
            "visibility": "public"
        }),
        Some(&token),
    )
    .await;
    let article_id = article.expect_ok()["id"].as_i64().unwrap();

    let detail = get_with_token(&app, "/api/admin/drive/nodes/12", &token).await;
    assert_eq!(detail.expect_ok()["ref_count"], 1, "详情应显示引用数");

    // 默认拒绝删除
    let resp = delete_with_token(&app, "/api/admin/drive/nodes/12", &token).await;
    assert_eq!(resp.code(), 50008, "被引用应返回 50008，实际 {}", resp.body);
    assert!(resp.message().contains("引用图片的文章"), "应列出文章标题");

    // 引用明细接口
    let refs = get_with_token(&app, "/api/admin/media/nodes/12/refs", &token).await;
    assert_eq!(refs.expect_ok()["count"], 1);

    // 强制删除可绕过
    let resp = delete_with_token(&app, "/api/admin/drive/nodes/12?force=true", &token).await;
    assert_eq!(resp.code(), 0);

    // 删除文章后清理引用
    delete_with_token(
        &app,
        &format!("/api/admin/blog/articles/{article_id}"),
        &token,
    )
    .await;
    let refs = get_with_token(&app, "/api/admin/media/nodes/13/refs", &token).await;
    assert_eq!(refs.expect_ok()["count"], 0);
}

#[tokio::test]
async fn settings_logo_counts_as_media_ref() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;
    seed_drive_tree(&app).await;

    let body = json!({
        "site_name": "JID",
        "logo_node_id": 12,
        "social_links": []
    });
    let resp = put_with_token(&app, "/api/admin/site-config", &token, &body).await;
    assert_eq!(resp.code(), 0, "保存配置失败: {}", resp.message());
    let resp = post_with_token(&app, "/api/admin/site-config/publish", &token).await;
    assert_eq!(resp.code(), 0);

    let detail = get_with_token(&app, "/api/admin/drive/nodes/12", &token).await;
    assert_eq!(detail.expect_ok()["ref_count"], 1, "Logo 应计入引用");

    let resp = delete_with_token(&app, "/api/admin/drive/nodes/12", &token).await;
    assert_eq!(resp.code(), 50008);
    assert!(
        resp.message().contains("JID"),
        "应列出站点配置名称，实际：{}",
        resp.message()
    );
}

#[tokio::test]
async fn cleanup_dirty_refs_removes_orphan_records() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;
    seed_drive_tree(&app).await;

    sqlx::query(
        "INSERT INTO media_ref (node_id, ref_type, ref_id, created_at) \
         VALUES (12, 'post', 9999, '2026-01-01T00:00:00Z')",
    )
    .execute(&app.pool)
    .await
    .unwrap();

    // 游客不可访问清理接口
    let guest = post_json(&app, "/api/admin/media/cleanup-refs", &json!({})).await;
    assert_eq!(guest.code(), 20001);

    let resp = post_with_token(&app, "/api/admin/media/cleanup-refs", &token).await;
    assert_eq!(resp.expect_ok()["deleted"], 1);
}

#[tokio::test]
async fn guest_can_open_public_but_not_private_media() {
    let app = create_test_app().await;
    seed_drive_tree(&app).await;

    std::fs::write(app.storage_dir.join("drive/media/a.png"), b"hello").unwrap();
    let (status, _, body) = get_bytes(&app, "/api/drive/file/12/content").await;
    assert_eq!(body, b"hello");
    assert_eq!(status.as_u16(), 200);
    assert!(body.is_empty() || !body.is_empty()); // 测试树里 a.png 是空内容占位

    let (status, _, _) = get_bytes(&app, "/api/drive/file/14/content").await;
    assert_eq!(status.as_u16(), 404, "私有父级阻断的文件对游客 404");
}

// ==================== N 系列：网盘交互 ====================

#[tokio::test]
async fn search_guest_prunes_private_but_admin_sees_all() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;
    seed_drive_tree(&app).await;

    // 游客只能搜到公开文件
    let guest = get(&app, "/api/drive/search?keyword=.png").await;
    let ids: Vec<i64> = guest.expect_ok()["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_i64().unwrap())
        .collect();
    assert!(ids.contains(&common::drive_ids::A_PNG));
    assert!(!ids.contains(&common::drive_ids::C_PNG));
    assert!(!ids.contains(&common::drive_ids::D_PNG));

    // 管理员全域 + 游客无权访问后台搜索
    let unauth = get(&app, "/api/admin/drive/search?keyword=.png").await;
    assert_eq!(unauth.code(), 20001);
    let admin = get_with_token(&app, "/api/admin/drive/search?keyword=.png", &token).await;
    let ids: Vec<i64> = admin.expect_ok()["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_i64().unwrap())
        .collect();
    assert!(ids.contains(&common::drive_ids::C_PNG));
    assert!(ids.contains(&common::drive_ids::D_PNG));
    assert!(admin.expect_ok()["items"][0]["full_path"]
        .as_str()
        .unwrap()
        .contains('/'));
}

#[tokio::test]
async fn content_endpoint_supports_range_and_download_increments_counter() {
    let app = create_test_app().await;
    seed_drive_file(
        &app,
        50,
        1,
        "hello.txt",
        "hello.txt",
        "public",
        b"0123456789",
    )
    .await;

    let request = axum::http::Request::builder()
        .method("GET")
        .uri("/api/drive/files/50/content")
        .header("host", "localhost")
        .header("range", "bytes=2-5")
        .body(axum::body::Body::empty())
        .unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status().as_u16(), 206);
    assert_eq!(response.headers()["content-range"], "bytes 2-5/10");
    assert_eq!(response.headers()["content-length"], "4");
    let bytes = http_body_util::BodyExt::collect(response.into_body())
        .await
        .unwrap()
        .to_bytes();
    assert_eq!(bytes.as_ref(), b"2345");

    let (status, _, _) = get_bytes(&app, "/api/drive/file/50/download").await;
    assert_eq!(status.as_u16(), 200);
    let token = setup_admin(&app).await;
    let detail = get_with_token(&app, "/api/admin/drive/nodes/50", &token).await;
    assert_eq!(detail.expect_ok()["download_count"], 1);
}

#[tokio::test]
async fn markdown_editor_reads_and_atomically_saves_file() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;
    seed_drive_file(&app, 60, 1, "note.md", "note.md", "public", b"# old").await;

    // 游客无权读写
    assert_eq!(
        get(&app, "/api/admin/drive/nodes/60/markdown").await.code(),
        20001
    );
    assert_eq!(
        put_json(
            &app,
            "/api/admin/drive/nodes/60/markdown",
            &json!({"content": "x"})
        )
        .await
        .code(),
        20001
    );

    let read = get_with_token(&app, "/api/admin/drive/nodes/60/markdown", &token).await;
    assert_eq!(read.expect_ok()["content"], "# old");

    let saved = put_with_token(
        &app,
        "/api/admin/drive/nodes/60/markdown",
        &token,
        &json!({"content": "# new content"}),
    )
    .await;
    assert_eq!(saved.code(), 0);
    let disk = std::fs::read_to_string(app.storage_dir.join("drive/note.md")).unwrap();
    assert_eq!(disk, "# new content");
    assert_eq!(saved.expect_ok()["size"], 13);

    // 非 .md 文件拒绝编辑
    seed_drive_file(&app, 61, 1, "a.png", "a.png", "public", b"x").await;
    let err = get_with_token(&app, "/api/admin/drive/nodes/61/markdown", &token).await;
    assert_eq!(err.code(), 50004);
}

#[tokio::test]
async fn media_dirs_creation_is_idempotent() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    assert_eq!(
        post_json(&app, "/api/admin/drive/media-dirs", &json!({}))
            .await
            .code(),
        20001
    );

    let first = post_with_token(&app, "/api/admin/drive/media-dirs", &token).await;
    assert_eq!(first.expect_ok()["created"].as_array().unwrap().len(), 4);
    let second = post_with_token(&app, "/api/admin/drive/media-dirs", &token).await;
    assert_eq!(second.expect_ok()["created"].as_array().unwrap().len(), 0);
    assert_eq!(second.expect_ok()["existing"].as_array().unwrap().len(), 4);
}

// ==================== P 系列：本地 Markdown 推送 ====================

#[tokio::test]
async fn markdown_push_parses_bom_crlf_and_conflict_strategies() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;
    seed_drive_tree(&app).await;

    let raw = "\u{FEFF}---\r\ntitle: Uploaded Post\r\nslug: uploaded-post\r\n\
               visibility: public\r\ncategory: 技术\r\ntags: [Rust, Vue]\r\n\
               cover: /api/drive/file/12/content\r\n---\r\n\
               ![img](/api/drive/file/12/content)\r\nHello world\r\n";

    // 游客不可上传解析
    let guest = post_multipart(
        &app,
        "/api/admin/blog/articles/parse-markdown",
        None,
        "post.md",
        raw.as_bytes(),
        "text/markdown",
    )
    .await;
    assert_eq!(guest.code(), 20001);

    let parsed = post_multipart(
        &app,
        "/api/admin/blog/articles/parse-markdown",
        Some(&token),
        "post.md",
        raw.as_bytes(),
        "text/markdown",
    )
    .await;
    let data = parsed.expect_ok();
    assert_eq!(data["title"], "Uploaded Post");
    assert_eq!(data["slug"], "uploaded-post");
    assert_eq!(data["visibility"], "public");
    assert_eq!(data["tags"].as_array().unwrap().len(), 2);
    assert!(data["conflict"].is_null());

    let import_body = json!({
        "filename": "post.md",
        "title": "Uploaded Post",
        "slug": "uploaded-post",
        "visibility": "public",
        "summary": "Summary",
        "category_name": "技术",
        "tag_names": ["Rust", "Vue"],
        "cover_node_id": 12,
        "content_md": data["content_md"],
        "original_md": data["original_md"],
        "conflict_strategy": "error"
    });

    let published = post_json_with_token(
        &app,
        "/api/admin/blog/articles/import-markdown",
        &import_body,
        Some(&token),
    )
    .await;
    let article_id = published.expect_ok()["article_id"].as_i64().unwrap();

    // 自动建立媒体引用
    let detail = get_with_token(&app, "/api/admin/drive/nodes/12", &token).await;
    assert_eq!(detail.expect_ok()["ref_count"], 1, "正文图片应建立引用");

    // 冲突策略 error
    let conflict = post_json_with_token(
        &app,
        "/api/admin/blog/articles/import-markdown",
        &import_body,
        Some(&token),
    )
    .await;
    assert_eq!(conflict.code(), 40002);

    // 冲突策略 create_new
    let mut create_new = import_body.clone();
    create_new["conflict_strategy"] = json!("create_new");
    let resp = post_json_with_token(
        &app,
        "/api/admin/blog/articles/import-markdown",
        &create_new,
        Some(&token),
    )
    .await;
    assert_eq!(resp.code(), 0);
    assert_ne!(resp.expect_ok()["article_id"].as_i64().unwrap(), article_id);

    // 冲突策略 overwrite（保留原 ID）
    let mut overwrite = import_body.clone();
    overwrite["conflict_strategy"] = json!("overwrite");
    overwrite["title"] = json!("Overwritten Post");
    let resp = post_json_with_token(
        &app,
        "/api/admin/blog/articles/import-markdown",
        &overwrite,
        Some(&token),
    )
    .await;
    assert_eq!(resp.code(), 0);
    assert_eq!(resp.expect_ok()["article_id"].as_i64().unwrap(), article_id);
    assert_eq!(resp.expect_ok()["overwritten"], true);
}

#[tokio::test]
async fn markdown_push_rejects_non_md_and_missing_file() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let bad = post_multipart(
        &app,
        "/api/admin/blog/articles/parse-markdown",
        Some(&token),
        "a.txt",
        b"hello",
        "text/plain",
    )
    .await;
    assert_eq!(bad.code(), 10003);

    let invalid = post_json_with_token(
        &app,
        "/api/admin/blog/articles/import-markdown",
        &json!({"conflict_strategy": "unknown"}),
        Some(&token),
    )
    .await;
    assert_eq!(invalid.code(), 10001);
}

// ==================== O 系列：SEO 与巡检 ====================

#[tokio::test]
async fn sitemap_and_robots_are_public_xml_and_text() {
    let app = create_test_app().await;
    seed_articles(
        &app,
        &[
            common::SeedArticle::new(1, "Public", "my-public", "public"),
            common::SeedArticle::new(2, "Private", "my-private", "private"),
        ],
    )
    .await;

    let (status, headers, bytes) = get_bytes(&app, "/sitemap.xml").await;
    assert_eq!(status.as_u16(), 200);
    assert!(headers["content-type"].to_str().unwrap().contains("xml"));
    let xml = String::from_utf8(bytes).unwrap();
    assert!(xml.contains("/blog/my-public"));
    assert!(!xml.contains("/blog/my-private"));

    let (status, headers, bytes) = get_bytes(&app, "/robots.txt").await;
    assert_eq!(status.as_u16(), 200);
    assert!(headers["content-type"]
        .to_str()
        .unwrap()
        .contains("text/plain"));
    let txt = String::from_utf8(bytes).unwrap();
    assert!(txt.contains("Sitemap:"));
}

#[tokio::test]
async fn health_check_reports_database_connectivity() {
    let app = create_test_app().await;
    let resp = get(&app, "/api/health").await;
    let data = resp.expect_ok();
    assert_eq!(data["database"]["connected"], true);
    assert!(data["database"]["latency_ms"].as_u64().is_some());
}

#[tokio::test]
async fn inspect_detects_x1_x2_x3_and_repairs_safe_ones() {
    let app = create_test_app().await;
    seed_drive_file(&app, 70, 1, "ok.txt", "ok.txt", "public", b"12345").await;
    // X1：库有盘无
    sqlx::query(
        "INSERT INTO drive_node (id, parent_id, name, kind, path, size, mime, permission, sort_order, created_at, updated_at) \
         VALUES (71, 1, 'ghost.txt', 'file', 'ghost.txt', 3, NULL, 'public', 0, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    // X2：盘有库无
    std::fs::write(app.storage_dir.join("drive/orphan.txt"), b"orphan").unwrap();
    // X3：大小不符
    sqlx::query("UPDATE drive_node SET size = 99 WHERE id = 70")
        .execute(&app.pool)
        .await
        .unwrap();

    let report = jid_backend::admin_ops::inspect::inspect(&app.pool, &app.storage_dir, false)
        .await
        .unwrap();
    assert_eq!(report.x1_missing_on_disk.len(), 1);
    assert_eq!(report.x2_orphan_on_disk.len(), 1);
    assert_eq!(report.x3_size_mismatch.len(), 1);
    assert_eq!(report.repaired, 0);

    let report = jid_backend::admin_ops::inspect::inspect(&app.pool, &app.storage_dir, true)
        .await
        .unwrap();
    assert_eq!(report.repaired, 2, "仅修复 X2 与 X3，不自动删库节点");
    assert!(!app.storage_dir.join("drive/orphan.txt").exists());
    let size: i64 = sqlx::query("SELECT size FROM drive_node WHERE id = 70")
        .fetch_one(&app.pool)
        .await
        .unwrap()
        .get("size");
    assert_eq!(size, 5);
}
