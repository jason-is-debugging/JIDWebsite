//! 认证与会话接口的集成测试。
//!
//! 覆盖契约 §3.4 的正常路径与错误路径，以及权限测试：
//! 游客调用后台接口被拒。

mod common;

use common::*;
use serde_json::json;
use tower::ServiceExt;

/// 登录成功返回 token 与管理员信息。
#[tokio::test]
async fn login_succeeds_with_correct_credentials() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    let resp = post_json(
        &app,
        "/api/auth/login",
        &json!({
            "username": "jason",
            "password": "JidSite2026"
        }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::OK);

    let data = resp.expect_ok();
    assert!(data["token"].as_str().is_some_and(|t| !t.is_empty()));
    assert!(data["expires_at"].as_str().is_some());
    assert_eq!(data["admin"]["username"], "jason");
    assert_eq!(data["admin"]["role"], "admin");
    // 绝不能回传密码哈希
    assert!(data["admin"].get("password_hash").is_none());
}

/// 密码错误返回 20004，且文案不区分"用户不存在"与"密码错误"。
#[tokio::test]
async fn login_with_wrong_password_returns_invalid_credentials() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    let resp = post_json(
        &app,
        "/api/auth/login",
        &json!({
            "username": "jason",
            "password": "WrongPass123"
        }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
    assert_eq!(resp.code(), 20004);
    assert_eq!(resp.message(), "用户名或密码错误");
}

/// 用户不存在返回完全相同的错误码与文案，防止账号枚举。
#[tokio::test]
async fn login_with_unknown_user_returns_same_error() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    let resp = post_json(
        &app,
        "/api/auth/login",
        &json!({
            "username": "nobody",
            "password": "WrongPass123"
        }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
    assert_eq!(resp.code(), 20004);
    assert_eq!(resp.message(), "用户名或密码错误");
}

/// 失败次数超限后账号被锁定，返回 20003（429，不是 401）。
#[tokio::test]
async fn repeated_failures_lock_the_account() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    // 连着失败 5 次
    for _ in 0..5 {
        let resp = post_json(
            &app,
            "/api/auth/login",
            &json!({
                "username": "jason",
                "password": "WrongPass123"
            }),
        )
        .await;
        assert_eq!(resp.code(), 20004);
    }

    // 第 6 次：即使密码正确也被锁
    let resp = post_json(
        &app,
        "/api/auth/login",
        &json!({
            "username": "jason",
            "password": "JidSite2026"
        }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(resp.code(), 20003);
    assert!(resp.message().contains("锁定"));
}

/// 登录成功返回的 token 可以访问 `/api/auth/me`。
#[tokio::test]
async fn bearer_token_authenticates_me_endpoint() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    let login = post_json(
        &app,
        "/api/auth/login",
        &json!({
            "username": "jason",
            "password": "JidSite2026"
        }),
    )
    .await;
    let token = login.expect_ok()["token"].as_str().unwrap().to_string();

    let resp = get_with_token(&app, "/api/auth/me", &token).await;

    assert_eq!(resp.status, axum::http::StatusCode::OK);
    let data = resp.expect_ok();
    assert_eq!(data["username"], "jason");
    assert_eq!(data["role"], "admin");
    assert!(data["session"]["expires_at"].as_str().is_some());
}

/// Cookie 通道同样有效。
#[tokio::test]
async fn cookie_authenticates_me_endpoint() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = get_with_cookie(&app, "/api/auth/me", &token).await;

    assert_eq!(resp.status, axum::http::StatusCode::OK);
    assert_eq!(resp.data()["username"], "jason");
}

/// 游客访问 `/api/auth/me` 返回 20001。
#[tokio::test]
async fn guest_cannot_access_me_endpoint() {
    let app = create_test_app().await;

    let resp = get(&app, "/api/auth/me").await;

    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
    assert_eq!(resp.code(), 20001);
    assert_eq!(resp.message(), "请先登录");
}

/// 无效 token 返回 20005。
#[tokio::test]
async fn invalid_token_returns_token_invalid() {
    let app = create_test_app().await;

    let resp = get_with_token(&app, "/api/auth/me", "not-a-real-token").await;

    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
    assert_eq!(resp.code(), 20005);
}

/// 会话过期返回 20002（契约 §3.4 定义的"会话已过期"）。
///
/// 契约把"过期"（20002）与"凭证无效"（20005）分成两个码 ——
/// 实现上必须能区分，否则 20002 成了死码。
#[tokio::test]
async fn expired_session_returns_session_expired() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    // 过期前是好的
    assert_eq!(
        get_with_token(&app, "/api/auth/me", &token).await.status,
        axum::http::StatusCode::OK
    );

    // 把过期时间改到过去
    expire_all_sessions(&app).await;

    let resp = get_with_token(&app, "/api/auth/me", &token).await;

    assert_eq!(
        resp.status,
        axum::http::StatusCode::UNAUTHORIZED,
        "过期会话仍然应当是 401"
    );
    assert_eq!(
        resp.code(),
        20002,
        "过期会话应当返回 20002，实际：{} ({})",
        resp.code(),
        resp.message()
    );
}

/// 过期会话与无效 token 对外都是 401 —— 区别只在错误码。
///
/// 这条锁住"可区分过期"不会改变对外的 HTTP 语义：
/// 游客与无效 token 的行为必须完全一致。
#[tokio::test]
async fn expired_and_invalid_token_both_return_401() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    expire_all_sessions(&app).await;

    let expired = get_with_token(&app, "/api/auth/me", &token).await;
    let invalid = get_with_token(&app, "/api/auth/me", "not-a-real-token").await;

    assert_eq!(expired.status, axum::http::StatusCode::UNAUTHORIZED);
    assert_eq!(invalid.status, axum::http::StatusCode::UNAUTHORIZED);

    // 错误码不同，但都是登录页场景
    assert_eq!(expired.code(), 20002);
    assert_eq!(invalid.code(), 20005);
}

/// 过期会话调后台接口同样返回 20002。
#[tokio::test]
async fn expired_session_on_admin_endpoint_returns_session_expired() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    expire_all_sessions(&app).await;

    let resp = get_with_token(&app, "/api/admin/site-config", &token).await;

    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
    assert_eq!(resp.code(), 20002);
}

/// 过期会话走 Cookie 通道也返回 20002。
#[tokio::test]
async fn expired_session_via_cookie_returns_session_expired() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    expire_all_sessions(&app).await;

    let resp = get_with_cookie(&app, "/api/auth/me", &token).await;

    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
    assert_eq!(resp.code(), 20002);
}

/// 登出后旧 token 立即失效。
#[tokio::test]
async fn logout_invalidates_the_token() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    // 登出前可以访问
    assert_eq!(
        get_with_token(&app, "/api/auth/me", &token).await.status,
        axum::http::StatusCode::OK
    );

    let logout = post_with_token(&app, "/api/auth/logout", &token).await;
    assert_eq!(logout.status, axum::http::StatusCode::OK);
    assert_eq!(logout.data()["logged_out"], true);

    // 登出后立即失效
    let after = get_with_token(&app, "/api/auth/me", &token).await;
    assert_eq!(after.status, axum::http::StatusCode::UNAUTHORIZED);
    assert_eq!(after.code(), 20005);
}

/// 登出清掉 Cookie。
#[tokio::test]
async fn logout_clears_cookie() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = post_with_token(&app, "/api/auth/logout", &token).await;

    let cookie = resp
        .headers
        .get("set-cookie")
        .and_then(|v| v.to_str().ok())
        .expect("应当下发清除 Cookie 的头");
    assert!(cookie.contains("Max-Age=0"));
}

/// 游客调用后台接口被拒（权限测试）。
#[tokio::test]
async fn guest_cannot_access_admin_endpoints() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    // 读草稿
    let resp = get(&app, "/api/admin/site-config").await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
    assert_eq!(resp.code(), 20001);

    // 保存草稿
    let resp = put_with_token(
        &app,
        "/api/admin/site-config",
        "invalid",
        &json!({"site_name": "X"}),
    )
    .await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);

    // 发布
    let resp = post_with_token(&app, "/api/admin/site-config/publish", "invalid").await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);

    // 放弃草稿
    let resp = post_with_token(&app, "/api/admin/site-config/reset", "invalid").await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);

    // 登出
    let resp = post_with_token(&app, "/api/auth/logout", "invalid").await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}

/// 写操作缺少 Origin 头被 CSRF 校验拦下。
#[tokio::test]
async fn write_without_origin_is_rejected() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    let resp = post_json_without_origin(
        &app,
        "/api/setup/admin",
        &json!({
            "username": "attacker",
            "password": "JidSite2026",
            "password_confirm": "JidSite2026"
        }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::BAD_REQUEST);
    assert_eq!(resp.code(), 10004);
    assert_eq!(resp.message(), "请求来源校验失败");
}

/// 写操作的 Origin 不在白名单内被拒绝。
#[tokio::test]
async fn write_with_foreign_origin_is_rejected() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    let request = axum::http::Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header("host", "localhost")
        .header("content-type", "application/json")
        .header("origin", "http://evil.example.com")
        .body(axum::body::Body::from(
            r#"{"username":"jason","password":"JidSite2026"}"#,
        ))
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

/// 登录失败后成功登录，会清掉失败计数。
#[tokio::test]
async fn successful_login_clears_failure_counter() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    // 失败 3 次
    for _ in 0..3 {
        post_json(
            &app,
            "/api/auth/login",
            &json!({
                "username": "jason",
                "password": "WrongPass123"
            }),
        )
        .await;
    }

    // 成功登录
    let resp = post_json(
        &app,
        "/api/auth/login",
        &json!({
            "username": "jason",
            "password": "JidSite2026"
        }),
    )
    .await;
    assert_eq!(resp.code(), 0);

    // 再失败 3 次不该触发锁定（计数已清零）
    for _ in 0..3 {
        let resp = post_json(
            &app,
            "/api/auth/login",
            &json!({
                "username": "jason",
                "password": "WrongPass123"
            }),
        )
        .await;
        assert_eq!(resp.code(), 20004);
    }

    // 正确密码仍然能登录
    let resp = post_json(
        &app,
        "/api/auth/login",
        &json!({
            "username": "jason",
            "password": "JidSite2026"
        }),
    )
    .await;
    assert_eq!(resp.code(), 0);
}
