//! B-25：`site_config.logo_url` 改为计算值。
//!
//! 契约（数据模型 §5.2 第 3 步）：
//!
//! ```text
//! logo_node_id 有值 → 用 node_id 解析出的网盘文件地址
//! logo_node_id 为 null 且 logo_url 有值 → 用 logo_url
//! 两者都为空 → 前端显示文字 Logo
//! ```
//!
//! 以及 §2.6 的校验要求：`logo_node_id` 有值时，
//! 该节点必须**存在且对访客可见**，否则报 `10003`。

mod common;

use common::TestApp;

/// 建一个已发布的站点配置。
///
/// 返回 `(app, token)`。
async fn published_site(app: &TestApp) -> String {
    common::setup_admin(app).await
}

/// 保存草稿。
async fn save_draft(app: &TestApp, token: &str, body: serde_json::Value) -> common::TestResponse {
    common::put_with_token(app, "/api/admin/site-config", token, &body).await
}

/// 只含必要字段的请求体，额外字段由调用方合并。
fn base_body() -> serde_json::Value {
    serde_json::json!({
        "site_name": "测试站点",
        "slogan": "s",
        "seo_description": "d",
        "about_md": "正文",
        "email": "",
        "social_links": [],
        "home": { "show_blog": true, "show_drive": true, "blog_count": 5, "drive_count": 5 },
    })
}

/// `logo_node_id` 有值 → `logo_url` 算成网盘文件地址。
#[tokio::test]
async fn logo_url_is_computed_from_node_id() {
    let app = common::create_test_app().await;
    let token = published_site(&app).await;

    // 节点 12 = `media/a.png`，permission=public。
    common::seed_drive_tree(&app).await;

    let mut body = base_body();
    body["logo_node_id"] = serde_json::json!(12);

    let saved = save_draft(&app, &token, body).await;
    assert_eq!(saved.code(), 0, "保存应当成功：{}", saved.message());

    // 发布
    let published = common::post_with_token(&app, "/api/admin/site-config/publish", &token).await;
    assert_eq!(published.code(), 0, "发布应当成功：{}", published.message());

    // 前台读到的 logo_url 是算出来的地址，不是库里存的
    let config = common::get(&app, "/api/site-config").await;
    assert_eq!(config.code(), 0);
    assert_eq!(
        config.data_str("logo_url"),
        "/api/drive/files/12/content",
        "logo_url 应当算成网盘文件地址"
    );
}

/// `logo_node_id` 为 null → 用库里存的 `logo_url`（阶段一行为不变）。
#[tokio::test]
async fn logo_url_falls_back_to_stored_value() {
    let app = common::create_test_app().await;
    let token = published_site(&app).await;

    let mut body = base_body();
    body["logo_url"] = serde_json::json!("/api/site-assets/logo.png");

    let saved = save_draft(&app, &token, body).await;
    assert_eq!(saved.code(), 0, "保存应当成功：{}", saved.message());

    let published = common::post_with_token(&app, "/api/admin/site-config/publish", &token).await;
    assert_eq!(published.code(), 0, "发布应当成功：{}", published.message());

    let config = common::get(&app, "/api/site-config").await;
    assert_eq!(config.code(), 0);
    assert_eq!(
        config.data_str("logo_url"),
        "/api/site-assets/logo.png",
        "没有节点引用时应当原样返回库里的地址"
    );
}

/// 两者都为空 → `logo_url` 是 `null`（前端显示文字 Logo）。
#[tokio::test]
async fn logo_url_is_null_when_nothing_configured() {
    let app = common::create_test_app().await;
    let token = published_site(&app).await;

    let saved = save_draft(&app, &token, base_body()).await;
    assert_eq!(saved.code(), 0, "保存应当成功：{}", saved.message());

    let published = common::post_with_token(&app, "/api/admin/site-config/publish", &token).await;
    assert_eq!(published.code(), 0, "发布应当成功：{}", published.message());

    let config = common::get(&app, "/api/site-config").await;
    assert_eq!(config.code(), 0);
    assert!(config.data().get("logo_url").is_none_or(|v| v.is_null()));
}

/// `logo_node_id` 指向**私有**节点 → 拒绝（`10003`）。
///
/// Logo 要展示给所有访客 —— 指向私有文件会让访客看到裂图。
#[tokio::test]
async fn logo_node_id_pointing_at_private_node_is_rejected() {
    let app = common::create_test_app().await;
    let token = published_site(&app).await;

    // 节点 4 = `media/secret`，permission=private。
    common::seed_drive_tree(&app).await;

    let mut body = base_body();
    body["logo_node_id"] = serde_json::json!(4);

    let saved = save_draft(&app, &token, body).await;
    assert_eq!(
        saved.code(),
        10003,
        "私有节点应当被拒绝：{}",
        saved.message()
    );
}

/// `logo_node_id` 指向**不存在的节点** → 拒绝（`10003`）。
#[tokio::test]
async fn logo_node_id_pointing_at_missing_node_is_rejected() {
    let app = common::create_test_app().await;
    let token = published_site(&app).await;

    let mut body = base_body();
    body["logo_node_id"] = serde_json::json!(999_999);

    let saved = save_draft(&app, &token, body).await;
    assert_eq!(
        saved.code(),
        10003,
        "不存在的节点应当被拒绝：{}",
        saved.message()
    );
}

/// `logo_node_id` 指向**目录** → 拒绝（`10003`）。
///
/// 目录没有可渲染的地址。
#[tokio::test]
async fn logo_node_id_pointing_at_directory_is_rejected() {
    let app = common::create_test_app().await;
    let token = published_site(&app).await;

    // 节点 2 = `media`，是目录。
    common::seed_drive_tree(&app).await;

    let mut body = base_body();
    body["logo_node_id"] = serde_json::json!(2);

    let saved = save_draft(&app, &token, body).await;
    assert_eq!(saved.code(), 10003, "目录应当被拒绝：{}", saved.message());
}

/// `logo_node_id` 指向**自身 public 但被 private 祖先阻断**的节点 → 拒绝。
///
/// 节点 14 = `media/secret/c.png`，自身 public，但祖先 `media/secret` 是 private。
/// 访客看不到它 —— Logo 不能指向它。
#[tokio::test]
async fn logo_node_id_blocked_by_private_ancestor_is_rejected() {
    let app = common::create_test_app().await;
    let token = published_site(&app).await;

    common::seed_drive_tree(&app).await;

    let mut body = base_body();
    body["logo_node_id"] = serde_json::json!(14);

    let saved = save_draft(&app, &token, body).await;
    assert_eq!(
        saved.code(),
        10003,
        "被 private 祖先阻断的节点应当被拒绝：{}",
        saved.message()
    );
}

/// `avatar_node_id` 与 `logo_node_id` 独立生效。
#[tokio::test]
async fn avatar_node_id_is_resolved_independently() {
    let app = common::create_test_app().await;
    let token = published_site(&app).await;

    common::seed_drive_tree(&app).await;

    let mut body = base_body();
    body["logo_node_id"] = serde_json::json!(12);
    body["avatar_node_id"] = serde_json::json!(13);

    let saved = save_draft(&app, &token, body).await;
    assert_eq!(saved.code(), 0, "保存应当成功：{}", saved.message());

    let published = common::post_with_token(&app, "/api/admin/site-config/publish", &token).await;
    assert_eq!(published.code(), 0, "发布应当成功：{}", published.message());

    let config = common::get(&app, "/api/site-config").await;
    assert_eq!(config.code(), 0);
    assert_eq!(config.data_str("logo_url"), "/api/drive/files/12/content");
    assert_eq!(config.data_str("avatar_url"), "/api/drive/files/13/content");
}
