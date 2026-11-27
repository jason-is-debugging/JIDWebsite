//! 站点配置接口的集成测试。
//!
//! 覆盖契约 §3.5 的正常路径与错误路径，以及权限测试。
//!
//! 重点验证：
//! - 前台只读到"已发布"版本，草稿内容绝不泄露
//! - 前台 `social_links` 只含启用项，后台含全部项
//! - 保存草稿不影响线上，发布后前台立即生效
//! - PUT 是整表覆盖

mod common;

use common::*;
use serde_json::json;

/// 一份完整的配置请求体。
fn config_body(site_name: &str) -> serde_json::Value {
    json!({
        "site_name": site_name,
        "logo_url": "/api/site-assets/logo.png",
        "avatar_url": null,
        "slogan": "记录代码、文件与生活",
        "seo_description": "JID 的个人站点",
        "footer_copyright": "© 2026 JID's Space",
        "icp_number": null,
        "about_md": "# 关于我",
        "email": "jason@example.com",
        "social_links": [
            {
                "name": "GitHub",
                "kind": "github",
                "url": "https://github.com/jason",
                "icon": "mdi:github",
                "enabled": true,
                "sort_order": 1
            },
            {
                "name": "已停用",
                "kind": "custom",
                "url": "https://example.com",
                "enabled": false,
                "sort_order": 2
            }
        ],
        "home": {
            "show_blog": true,
            "show_drive": false,
            "blog_count": 5,
            "drive_count": 3
        }
    })
}

/// 未发布任何配置时，前台接口返回 404 + 10003。
///
/// 这是全新部署的正常状态，不是故障。
#[tokio::test]
async fn published_config_404_before_any_publish() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    let resp = get(&app, "/api/site-config").await;

    assert_eq!(resp.status, axum::http::StatusCode::NOT_FOUND);
    assert_eq!(resp.code(), 30002);
    assert_eq!(resp.message(), "站点配置尚未发布");
}

/// 保存草稿后，前台读到的仍是"未发布"。
#[tokio::test]
async fn saving_draft_does_not_affect_published_view() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &config_body("JID Space"),
    )
    .await;
    assert_eq!(resp.status, axum::http::StatusCode::OK);

    // 前台仍然读不到
    let published = get(&app, "/api/site-config").await;
    assert_eq!(published.status, axum::http::StatusCode::NOT_FOUND);
}

/// 发布后前台立刻读到新版本。
#[tokio::test]
async fn publish_makes_config_visible_to_public() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &config_body("JID Space"),
    )
    .await;

    let publish = post_with_token(&app, "/api/admin/site-config/publish", &token).await;
    assert_eq!(publish.status, axum::http::StatusCode::OK);
    assert_eq!(publish.data()["status"], "published");
    assert!(publish.data()["published_at"].as_str().is_some());

    let resp = get(&app, "/api/site-config").await;
    assert_eq!(resp.status, axum::http::StatusCode::OK);

    let data = resp.expect_ok();
    assert_eq!(data["site_name"], "JID Space");
    assert_eq!(data["status"], "published");
    assert_eq!(data["slogan"], "记录代码、文件与生活");
    assert_eq!(data["home"]["drive_count"], 3);
}

/// 前台的 `social_links` 只含启用项，后台含全部项。
///
/// 契约 §八 第 2 条明确要求两者内容不同。
#[tokio::test]
async fn public_social_links_exclude_disabled_items() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &config_body("JID Space"),
    )
    .await;
    post_with_token(&app, "/api/admin/site-config/publish", &token).await;

    // 前台：只含启用的
    let public = get(&app, "/api/site-config").await;
    let links = public.expect_ok()["social_links"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0]["name"], "GitHub");

    // 后台：含停用的
    let draft = get_with_token(&app, "/api/admin/site-config", &token).await;
    let links = draft.expect_ok()["social_links"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(links.len(), 2);
}

/// 草稿不存在时，后台读接口从已发布版本派生，且 `source` 标为 `published`。
#[tokio::test]
async fn draft_is_derived_from_published_when_absent() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &config_body("JID Space"),
    )
    .await;
    post_with_token(&app, "/api/admin/site-config/publish", &token).await;

    // 删掉草稿，模拟"只有已发布版本"的状态
    post_with_token(&app, "/api/admin/site-config/reset", &token).await;

    let resp = get_with_token(&app, "/api/admin/site-config", &token).await;
    let data = resp.expect_ok();
    assert_eq!(data["status"], "draft");
    assert_eq!(data["source"], "published");
    assert_eq!(data["site_name"], "JID Space");
}

/// 草稿与已发布一致时，`has_unpublished_changes` 为 false。
#[tokio::test]
async fn has_unpublished_changes_is_false_after_publish() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &config_body("JID Space"),
    )
    .await;
    post_with_token(&app, "/api/admin/site-config/publish", &token).await;

    let resp = get_with_token(&app, "/api/admin/site-config", &token).await;
    assert_eq!(resp.data()["has_unpublished_changes"], false);
}

/// 改了草稿后，`has_unpublished_changes` 为 true。
#[tokio::test]
async fn has_unpublished_changes_is_true_after_edit() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &config_body("JID Space"),
    )
    .await;
    post_with_token(&app, "/api/admin/site-config/publish", &token).await;

    put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &config_body("新名字"),
    )
    .await;

    let resp = get_with_token(&app, "/api/admin/site-config", &token).await;
    assert_eq!(resp.data()["has_unpublished_changes"], true);
}

/// PUT 是整表覆盖：没提交的字段被清空。
#[tokio::test]
async fn put_overwrites_whole_table() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    // 先存一份完整的
    put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &config_body("JID Space"),
    )
    .await;

    // 再存一份只带 site_name 的（其余字段被清空）
    let resp = put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &json!({"site_name": "只有名字"}),
    )
    .await;
    assert_eq!(resp.status, axum::http::StatusCode::OK);

    let draft = get_with_token(&app, "/api/admin/site-config", &token).await;
    let data = draft.expect_ok();
    assert_eq!(data["site_name"], "只有名字");
    assert_eq!(data["slogan"], serde_json::Value::Null);
    assert_eq!(data["email"], serde_json::Value::Null);
    assert!(data["social_links"].as_array().unwrap().is_empty());
}

/// 站点名为空返回 10003。
#[tokio::test]
async fn save_draft_rejects_empty_site_name() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &json!({"site_name": "   "}),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(resp.code(), 10003);
    assert_eq!(resp.message(), "站点名不能为空");
}

/// URL 格式非法返回 10003。
#[tokio::test]
async fn save_draft_rejects_invalid_url() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &json!({"site_name": "JID", "logo_url": "javascript:alert(1)"}),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(resp.code(), 10003);
    assert!(resp.message().contains("Logo"));
}

/// 协议相对 URL 被拒 —— 浏览器会把它解析成站外地址。
///
/// `//evil.com/x.png` 在浏览器里解析成 `https://evil.com/x.png`，
/// 后端放行等于把 Logo 换成站外内容。
#[tokio::test]
async fn save_draft_rejects_protocol_relative_logo_url() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &json!({"site_name": "JID", "logo_url": "//evil.com/x.png"}),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(resp.code(), 10003);
}

/// 含目录穿越的站内路径被拒。
#[tokio::test]
async fn save_draft_rejects_traversal_logo_url() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    for bad in [
        "/../../etc/passwd",
        "/api/site-assets/../../etc/passwd",
        "/a/../b",
    ] {
        let resp = put_with_token(
            &app,
            "/api/admin/site-config",
            &token,
            &json!({"site_name": "JID", "logo_url": bad}),
        )
        .await;

        assert_eq!(
            resp.status,
            axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            "目录穿越应当被拒：{bad}"
        );
        assert_eq!(resp.code(), 10003);
    }
}

/// 服务端生成的素材路径与正常外链都放行。
#[tokio::test]
async fn save_draft_accepts_generated_asset_path_and_external_url() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &json!({
            "site_name": "JID",
            "logo_url": "/api/site-assets/2026/11/27/sa_0123456789abcdef.png",
            "avatar_url": "https://example.com/a.png"
        }),
    )
    .await;

    assert_eq!(
        resp.status,
        axum::http::StatusCode::OK,
        "实际：{}",
        resp.message()
    );
}

/// 社交链接里的空 host 与引号注入被拒。
#[tokio::test]
async fn save_draft_rejects_social_link_url_injection() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    for bad in [
        "https://",
        "http://",
        "https://x.com\"onmouseover=alert(1)",
        "https://x.com/a b",
    ] {
        let resp = put_with_token(
            &app,
            "/api/admin/site-config",
            &token,
            &json!({
                "site_name": "JID",
                "social_links": [
                    {"name": "Bad", "kind": "github", "url": bad, "enabled": true, "sort_order": 1}
                ]
            }),
        )
        .await;

        assert_eq!(
            resp.status,
            axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            "非法社交链接地址应当被拒：{bad}"
        );
        assert_eq!(resp.code(), 10003);
    }
}

/// 正常的社交链接与邮件地址照常放行。
#[tokio::test]
async fn save_draft_accepts_valid_social_link_urls() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &json!({
            "site_name": "JID",
            "social_links": [
                {"name": "GitHub", "kind": "github", "url": "https://github.com/x", "enabled": true, "sort_order": 1},
                {"name": "邮箱", "kind": "email", "url": "mailto:a@b.com", "enabled": true, "sort_order": 2},
                {"name": "关于", "kind": "custom", "url": "/about", "enabled": true, "sort_order": 3}
            ]
        }),
    )
    .await;

    assert_eq!(
        resp.status,
        axum::http::StatusCode::OK,
        "实际：{}",
        resp.message()
    );
}

/// 邮箱格式非法返回 10003。
#[tokio::test]
async fn save_draft_rejects_invalid_email() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &json!({"site_name": "JID", "email": "not-an-email"}),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(resp.code(), 10003);
    assert_eq!(resp.message(), "邮箱地址格式不正确");
}

/// 首页条数越界返回 10003。
#[tokio::test]
async fn save_draft_rejects_out_of_range_count() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &json!({
            "site_name": "JID",
            "home": {"show_blog": true, "show_drive": true, "blog_count": 99, "drive_count": 5}
        }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(resp.code(), 10003);
    assert!(resp.message().contains("1~20"));
}

/// 社交链接项非法时，报错说明是第几个。
#[tokio::test]
async fn save_draft_reports_which_social_link_is_invalid() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &json!({
            "site_name": "JID",
            "social_links": [
                {"name": "GitHub", "kind": "github", "url": "https://github.com/j", "enabled": true},
                {"name": "坏链接", "kind": "github", "url": "javascript:alert(1)", "enabled": true}
            ]
        }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(resp.message(), "第 2 个社交链接配置不正确");
}

/// 放弃草稿后回到已发布版本的内容。
#[tokio::test]
async fn reset_draft_restores_published_content() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    put_with_token(&app, "/api/admin/site-config", &token, &config_body("原版")).await;
    post_with_token(&app, "/api/admin/site-config/publish", &token).await;

    // 改草稿
    put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &config_body("改过的"),
    )
    .await;

    // 放弃草稿
    let resp = post_with_token(&app, "/api/admin/site-config/reset", &token).await;
    assert_eq!(resp.status, axum::http::StatusCode::OK);
    assert_eq!(resp.data()["source"], "published");

    let draft = get_with_token(&app, "/api/admin/site-config", &token).await;
    assert_eq!(draft.data()["site_name"], "原版");
}

/// 重复发布允许，会产生新的版本号。
#[tokio::test]
async fn repeated_publish_increments_version() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    put_with_token(&app, "/api/admin/site-config", &token, &config_body("JID")).await;

    let first = post_with_token(&app, "/api/admin/site-config/publish", &token).await;
    let second = post_with_token(&app, "/api/admin/site-config/publish", &token).await;

    assert!(second.data_i64("version") > first.data_i64("version"));
}

/// 公开接口读已发布配置，带短缓存头。
#[tokio::test]
async fn published_config_has_cache_header() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    put_with_token(&app, "/api/admin/site-config", &token, &config_body("JID")).await;
    post_with_token(&app, "/api/admin/site-config/publish", &token).await;

    let resp = get(&app, "/api/site-config").await;

    let cache = resp
        .headers
        .get("cache-control")
        .and_then(|v| v.to_str().ok())
        .expect("应当带 Cache-Control 头");
    assert!(cache.contains("max-age=60"));
}

/// 游客读后台草稿接口被拒（权限测试）。
#[tokio::test]
async fn guest_cannot_read_draft_config() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    let resp = get(&app, "/api/admin/site-config").await;

    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
    assert_eq!(resp.code(), 20001);
}

/// 游客读公开配置接口是允许的（正常路径）。
#[tokio::test]
async fn guest_can_read_published_config() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    put_with_token(&app, "/api/admin/site-config", &token, &config_body("JID")).await;
    post_with_token(&app, "/api/admin/site-config/publish", &token).await;

    let resp = get(&app, "/api/site-config").await;
    assert_eq!(resp.status, axum::http::StatusCode::OK);
}

/// 保存草稿时，服务端给没有 id 的社交链接分配 `sl_` 前缀 id。
///
/// 契约 §2.3 要求前端拿到稳定 id 才能做局部更新。
#[tokio::test]
async fn save_draft_assigns_social_link_ids() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    put_with_token(&app, "/api/admin/site-config", &token, &config_body("JID")).await;

    let draft = get_with_token(&app, "/api/admin/site-config", &token).await;
    let links = draft.expect_ok()["social_links"]
        .as_array()
        .unwrap()
        .clone();

    assert_eq!(links.len(), 2);
    for link in links {
        let id = link["id"].as_str().expect("链接应当带 id");
        assert!(id.starts_with("sl_"), "id 应当以 sl_ 开头：{id}");
        assert_eq!(id.len(), 19, "id 应当是 sl_ + 16 位十六进制");
        assert!(
            id[3..].chars().all(|c| c.is_ascii_hexdigit()),
            "id 后缀应当是十六进制：{id}"
        );
    }
}

/// 二次保存时回传已有 id —— id 保持不变。
///
/// 契约 §2.3：客户端**必须回传已有的 id**，否则编辑会被当成
/// "删掉全部旧条目 + 新增全部条目"。
#[tokio::test]
async fn resaving_draft_keeps_existing_social_link_ids() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    put_with_token(&app, "/api/admin/site-config", &token, &config_body("JID")).await;

    let first = get_with_token(&app, "/api/admin/site-config", &token).await;
    let first_id = first.expect_ok()["social_links"][0]["id"]
        .as_str()
        .expect("应当有 id")
        .to_string();

    // 前端把读回来的 id 原样回传
    let mut body = config_body("JID");
    body["social_links"][0]["id"] = serde_json::Value::String(first_id.clone());

    put_with_token(&app, "/api/admin/site-config", &token, &body).await;

    let second = get_with_token(&app, "/api/admin/site-config", &token).await;
    let second_id = second.expect_ok()["social_links"][0]["id"]
        .as_str()
        .expect("应当有 id")
        .to_string();

    assert_eq!(first_id, second_id, "回传 id 后不该换 id");
}

/// 不回传 id 时全部当作新条目 —— id 全部重新生成。
///
/// 这是契约 §2.3 明确定义的行为，不是 bug。
#[tokio::test]
async fn resaving_without_ids_regenerates_them() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    put_with_token(&app, "/api/admin/site-config", &token, &config_body("JID")).await;

    let first = get_with_token(&app, "/api/admin/site-config", &token).await;
    let first_id = first.expect_ok()["social_links"][0]["id"]
        .as_str()
        .expect("应当有 id")
        .to_string();

    // 不带 id 再存一次 —— config_body 本身就不含 id
    put_with_token(&app, "/api/admin/site-config", &token, &config_body("JID")).await;

    let second = get_with_token(&app, "/api/admin/site-config", &token).await;
    let second_id = second.expect_ok()["social_links"][0]["id"]
        .as_str()
        .expect("应当有 id")
        .to_string();

    assert_ne!(first_id, second_id, "不回传 id 视作全新条目");
}

/// 前端自己编的 id 会被丢弃，服务端重新分配。
#[tokio::test]
async fn client_supplied_social_link_id_is_replaced() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &json!({
            "site_name": "JID",
            "social_links": [
                {
                    "id": "client-made-id",
                    "name": "GitHub",
                    "kind": "github",
                    "url": "https://github.com/j",
                    "enabled": true
                }
            ]
        }),
    )
    .await;

    let draft = get_with_token(&app, "/api/admin/site-config", &token).await;
    let id = draft.expect_ok()["social_links"][0]["id"]
        .as_str()
        .expect("应当有 id");

    assert_ne!(id, "client-made-id");
    assert!(id.starts_with("sl_"));
}

/// 已发布版本的链接同样带 id。
#[tokio::test]
async fn published_social_links_carry_ids() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    put_with_token(&app, "/api/admin/site-config", &token, &config_body("JID")).await;
    post_with_token(&app, "/api/admin/site-config/publish", &token).await;

    let public = get(&app, "/api/site-config").await;
    let links = public.expect_ok()["social_links"]
        .as_array()
        .unwrap()
        .clone();

    assert_eq!(links.len(), 1);
    assert!(links[0]["id"]
        .as_str()
        .expect("应当有 id")
        .starts_with("sl_"));
}
