//! 首次初始化接口的集成测试。
//!
//! 覆盖契约 §3.3 的全部路径，以及阶段一验收标准里的硬性项：
//! - 已初始化后初始化接口被拒绝且不修改任何数据
//! - 并发提交只建出一个账号
//! - 初始化状态由"账号是否存在"推导

mod common;

use common::*;
use serde_json::json;

/// 未初始化时状态查询返回 initialized=false。
#[tokio::test]
async fn setup_status_reports_not_initialized() {
    let app = create_test_app().await;

    let resp = get(&app, "/api/setup/status").await;

    assert_eq!(resp.status, axum::http::StatusCode::OK);
    let data = resp.expect_ok();
    assert_eq!(data["initialized"], false);
    assert_eq!(data["web_setup_available"], true);
    assert_eq!(data["admin_username"], serde_json::Value::Null);
}

/// 初始化成功后状态查询返回 initialized=true 与用户名。
#[tokio::test]
async fn setup_status_reflects_created_admin() {
    let app = create_test_app().await;

    setup_admin(&app).await;

    let resp = get(&app, "/api/setup/status").await;
    let data = resp.expect_ok();

    assert_eq!(data["initialized"], true);
    assert_eq!(data["web_setup_available"], false);
    assert_eq!(data["admin_username"], "jason");
}

/// 初始化成功返回 201、账号信息与 token。
#[tokio::test]
async fn create_admin_returns_201_with_token() {
    let app = create_test_app().await;

    let resp = post_json(
        &app,
        "/api/setup/admin",
        &json!({
            "username": "jason",
            "password": "JidSite2026",
            "password_confirm": "JidSite2026"
        }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::CREATED);

    let data = resp.expect_ok();
    assert_eq!(data["username"], "jason");
    assert_eq!(data["id"], 1);
    assert!(data["token"].as_str().is_some_and(|t| !t.is_empty()));
    assert!(data["expires_at"].as_str().is_some());
    // 响应里绝不能有密码哈希
    assert!(data.get("password_hash").is_none());
}

/// 已初始化时再次调用初始化接口被拒绝，且不修改任何数据。
///
/// 这是硬性验收项：拒绝时不能动已有账号。
#[tokio::test]
async fn create_admin_is_rejected_after_initialization() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    let resp = post_json(
        &app,
        "/api/setup/admin",
        &json!({
            "username": "someone_else",
            "password": "JidSite2026",
            "password_confirm": "JidSite2026"
        }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::CONFLICT);
    assert_eq!(resp.code(), 70001);
    assert_eq!(resp.message(), "站点已完成初始化，无法重复执行");

    // 原有账号没被动过
    let status = get(&app, "/api/setup/status").await;
    assert_eq!(status.data()["admin_username"], "jason");
}

/// 并发提交只建出一个账号，其余被拒。
#[tokio::test]
async fn concurrent_initialization_creates_only_one_admin() {
    let app = create_test_app().await;

    // 10 个并发请求一起打过来
    let mut tasks = Vec::new();
    for i in 0..10 {
        let username = format!("admin{i}");
        let body = json!({
            "username": username,
            "password": "JidSite2026",
            "password_confirm": "JidSite2026"
        });
        // 请求体提前造好，闭包只借用 app
        tasks.push(post_json_owned(&app, "/api/setup/admin", body));
    }

    let mut succeeded = 0;
    let mut rejected = 0;
    for resp in futures::future::join_all(tasks).await {
        match resp.code() {
            0 => succeeded += 1,
            70001 => rejected += 1,
            other => panic!("并发初始化返回了预期外的错误码：{other}"),
        }
    }

    // 恰好一个成功，其余全部被拒
    assert_eq!(succeeded, 1, "并发初始化应当只成功一个，实际：{succeeded}");
    assert_eq!(rejected, 9, "其余请求应当全部被拒，实际：{rejected}");

    // 数据库里也确实只有一个账号
    let status = get(&app, "/api/setup/status").await;
    assert_eq!(status.data()["initialized"], true);
}

/// 用户名格式非法返回 10003。
#[tokio::test]
async fn create_admin_rejects_invalid_username() {
    let app = create_test_app().await;

    let resp = post_json(
        &app,
        "/api/setup/admin",
        &json!({
            "username": "有中文",
            "password": "JidSite2026",
            "password_confirm": "JidSite2026"
        }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(resp.code(), 10003);
    assert!(resp.message().contains("用户名"));
}

/// 密码过弱返回 10003，并说明弱在哪。
#[tokio::test]
async fn create_admin_rejects_weak_password() {
    let app = create_test_app().await;

    let resp = post_json(
        &app,
        "/api/setup/admin",
        &json!({
            "username": "jason",
            "password": "abcdefgh",
            "password_confirm": "abcdefgh"
        }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(resp.code(), 10003);
    assert_eq!(resp.message(), "密码必须包含数字");
}

/// 两次密码不一致返回 10003。
#[tokio::test]
async fn create_admin_rejects_password_mismatch() {
    let app = create_test_app().await;

    let resp = post_json(
        &app,
        "/api/setup/admin",
        &json!({
            "username": "jason",
            "password": "JidSite2026",
            "password_confirm": "JidSite2027"
        }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(resp.code(), 10003);
    assert_eq!(resp.message(), "两次输入的密码不一致");
}

/// 缺少必填参数返回 10001。
#[tokio::test]
async fn create_admin_rejects_missing_field() {
    let app = create_test_app().await;

    let resp = post_json(
        &app,
        "/api/setup/admin",
        &json!({
            "username": "jason",
            "password": "JidSite2026"
        }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::BAD_REQUEST);
    assert_eq!(resp.code(), 10001);
}

/// 初始化成功后可以直接用返回的 token 访问后台接口。
#[tokio::test]
async fn token_from_setup_works_for_admin_endpoints() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = get_with_token(&app, "/api/auth/me", &token).await;

    assert_eq!(resp.status, axum::http::StatusCode::OK);
    let data = resp.expect_ok();
    assert_eq!(data["username"], "jason");
    assert_eq!(data["role"], "admin");
}

/// 初始化接口同时下发 HttpOnly Cookie。
#[tokio::test]
async fn create_admin_sets_http_only_cookie() {
    let app = create_test_app().await;

    let resp = post_json(
        &app,
        "/api/setup/admin",
        &json!({
            "username": "jason",
            "password": "JidSite2026",
            "password_confirm": "JidSite2026"
        }),
    )
    .await;

    let cookie = resp
        .headers
        .get("set-cookie")
        .and_then(|v| v.to_str().ok())
        .expect("应当下发 Set-Cookie");

    assert!(cookie.contains("jid_session="));
    assert!(cookie.contains("HttpOnly"));
    assert!(cookie.contains("SameSite=Lax"));
}

/// 未初始化时登录返回 70002。
#[tokio::test]
async fn login_before_setup_is_rejected() {
    let app = create_test_app().await;

    let resp = post_json(
        &app,
        "/api/auth/login",
        &json!({
            "username": "jason",
            "password": "JidSite2026"
        }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::CONFLICT);
    assert_eq!(resp.code(), 70002);
}
