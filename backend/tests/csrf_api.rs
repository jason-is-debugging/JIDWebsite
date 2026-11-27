//! 来源校验（CSRF 防护）的集成回归测试。
//!
//! **这个文件的存在理由是一个真实的安全发现。**
//!
//! `origin_guard` 中间件原本只挂在后台路由上，导致两个**公开的写接口**
//! 没有被来源校验保护：
//!
//! | 接口 | 认证 | 被保护前的漏洞 |
//! | --- | --- | --- |
//! | `POST /api/setup/admin` | 公开 | **初始化抢夺** —— 攻击者让受害者浏览器抢先建管理员账号 |
//! | `POST /api/auth/login` | 公开 | **登录 CSRF** —— 攻击者用自己的账号登录受害者浏览器，之后受害者的操作都记在攻击者账号下 |
//!
//! 关键点：来源校验与"是否需要认证"是**正交**的两件事。
//! 登录接口看起来"无害"（只是返回 token），但 **Cookie 通道会自动携带凭据**，
//! 所以它必须和后台接口一样受保护。
//!
//! 契约依据：契约 §4.1「来源校验的覆盖范围」—— `origin_guard` 必须覆盖整个
//! `/api` 路由、在 `auth` 之前、中间件内部按方法跳过 `GET`/`HEAD`/`OPTIONS`。
//!
//! 这些测试是**回归锁**：以后有人改路由挂载、把 `origin_guard` 挪回只挂后台，
//! 这里会立刻失败。

mod common;

use common::*;
use serde_json::json;
use tower::ServiceExt;

/// 一个不属于白名单的外站来源。
const FOREIGN_ORIGIN: &str = "http://evil.example.com";

/// 初始化请求体。
fn setup_body(username: &str) -> serde_json::Value {
    json!({
        "username": username,
        "password": "JidSite2026",
        "password_confirm": "JidSite2026"
    })
}

/// 登录请求体。
fn login_body(username: &str) -> serde_json::Value {
    json!({
        "username": username,
        "password": "JidSite2026"
    })
}

// ---------------------------------------------------------------------------
// POST /api/setup/admin —— 初始化抢夺
// ---------------------------------------------------------------------------

/// 初始化接口带外站 Origin 被拒绝。
///
/// 这是"初始化抢夺"的防护：攻击者构造的跨站表单会被拦下。
#[tokio::test]
async fn setup_admin_with_foreign_origin_is_rejected() {
    let app = create_test_app().await;

    let resp = post_json_with_origin(
        &app,
        "/api/setup/admin",
        &setup_body("attacker"),
        Some(FOREIGN_ORIGIN),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::BAD_REQUEST);
    assert_eq!(resp.code(), 10004);
    assert_eq!(resp.message(), "请求来源校验失败");
}

/// 初始化接口带外站 Origin 被拒绝时，数据库里不能多出管理员账号。
///
/// 断言的是**数据库里的客观事实**，不是只看错误码 —— 否则"拒绝了但偷偷建了号"
/// 这种最坏情况会漏过去。
#[tokio::test]
async fn setup_admin_with_foreign_origin_creates_no_admin_account() {
    let app = create_test_app().await;

    let resp = post_json_with_origin(
        &app,
        "/api/setup/admin",
        &setup_body("attacker"),
        Some(FOREIGN_ORIGIN),
    )
    .await;
    assert_eq!(resp.code(), 10004);

    // 库里必须一个账号都没有
    assert_eq!(
        count_admin_accounts(&app).await,
        0,
        "来源校验失败时不应创建任何管理员账号"
    );

    // 状态查询也仍然显示"未初始化"
    let status = get(&app, "/api/setup/status").await;
    assert_eq!(status.data()["initialized"], false);
}

/// 初始化接口完全不带 Origin（也不带 Referer）被拒绝。
///
/// 跨站表单提交时浏览器可能不带 Origin，此时必须靠 Referer 兜底；
/// 两者都没有说明来源不可知，一律拒绝。
#[tokio::test]
async fn setup_admin_without_origin_is_rejected() {
    let app = create_test_app().await;

    let resp = post_json_without_origin(&app, "/api/setup/admin", &setup_body("attacker")).await;

    assert_eq!(resp.status, axum::http::StatusCode::BAD_REQUEST);
    assert_eq!(resp.code(), 10004);
    assert_eq!(count_admin_accounts(&app).await, 0);
}

/// 初始化接口带合法 Origin 时**必须成功**。
///
/// 这条例外很重要：加防护不能把正常流程也堵死。
/// 如果这条挂了，说明中间件挂错位置或者白名单读错了。
#[tokio::test]
async fn setup_admin_with_legal_origin_succeeds() {
    let app = create_test_app().await;

    let resp = post_json_with_origin(
        &app,
        "/api/setup/admin",
        &setup_body("jason"),
        Some(TEST_ORIGIN),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::CREATED);
    assert_eq!(resp.code(), 0);

    let data = resp.expect_ok();
    assert_eq!(data["username"], "jason");
    assert!(data["token"].as_str().is_some_and(|t| !t.is_empty()));

    // 库里确实建出了账号
    assert_eq!(count_admin_accounts(&app).await, 1);
}

// ---------------------------------------------------------------------------
// POST /api/auth/login —— 登录 CSRF
// ---------------------------------------------------------------------------

/// 登录接口带外站 Origin 被拒绝。
///
/// 这是登录 CSRF 的防护。攻击者用自己的账号在受害者浏览器里登录，
/// 之后受害者的所有操作都会被记到攻击者账号下。
#[tokio::test]
async fn login_with_foreign_origin_is_rejected() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    let resp = post_json_with_origin(
        &app,
        "/api/auth/login",
        &login_body("jason"),
        Some(FOREIGN_ORIGIN),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::BAD_REQUEST);
    assert_eq!(resp.code(), 10004);
    assert_eq!(resp.message(), "请求来源校验失败");
}

/// 登录接口带外站 Origin 被拒绝时，不下发会话 Cookie。
///
/// 登录 CSRF 的危害正是"Cookie 被写进受害者浏览器"，所以必须确认
/// 被拒绝的请求一个 `Set-Cookie` 都没发出去。
#[tokio::test]
async fn login_with_foreign_origin_sets_no_cookie() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    let resp = post_json_with_origin(
        &app,
        "/api/auth/login",
        &login_body("jason"),
        Some(FOREIGN_ORIGIN),
    )
    .await;

    assert_eq!(resp.code(), 10004);
    assert!(
        resp.headers.get("set-cookie").is_none(),
        "来源校验失败的登录请求不应下发会话 Cookie"
    );
}

/// 登录接口不带 Origin 被拒绝。
#[tokio::test]
async fn login_without_origin_is_rejected() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    let resp = post_json_without_origin(&app, "/api/auth/login", &login_body("jason")).await;

    assert_eq!(resp.status, axum::http::StatusCode::BAD_REQUEST);
    assert_eq!(resp.code(), 10004);
}

/// 登录接口带合法 Origin 时**必须成功登录**。
///
/// 加防护不能把正常登录流程堵死。
#[tokio::test]
async fn login_with_legal_origin_succeeds() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    let resp = post_json_with_origin(
        &app,
        "/api/auth/login",
        &login_body("jason"),
        Some(TEST_ORIGIN),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::OK);
    assert_eq!(resp.code(), 0);

    let data = resp.expect_ok();
    assert!(data["token"].as_str().is_some_and(|t| !t.is_empty()));
    assert_eq!(data["admin"]["username"], "jason");
    assert_eq!(data["admin"]["role"], "admin");
}

/// 登录接口带合法 Origin 时，Origin 缺失但 Referer 合法也放行。
///
/// 部分老浏览器不发送 Origin，回退看 Referer 是标准做法（契约 §4.1 实现要点 3）。
#[tokio::test]
async fn login_without_origin_but_legal_referer_is_allowed() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    let resp = post_json_with_referer(
        &app,
        "/api/auth/login",
        &login_body("jason"),
        Some("http://localhost:5173/admin/login"),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::OK);
    assert_eq!(resp.code(), 0);
    assert!(resp.expect_ok()["token"]
        .as_str()
        .is_some_and(|t| !t.is_empty()));
}

/// Origin 与 Referer 都缺失时拒绝。
#[tokio::test]
async fn login_without_origin_and_referer_is_rejected() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    let resp = post_json_with_referer(&app, "/api/auth/login", &login_body("jason"), None).await;

    assert_eq!(resp.status, axum::http::StatusCode::BAD_REQUEST);
    assert_eq!(resp.code(), 10004);
}

/// Origin 非法但 Referer 合法时**仍然拒绝**。
///
/// Origin 优先，不能被一个合法的 Referer 绕过 —— 否则攻击者只要在
/// 跨站场景里想办法塞一个合法 Referer 就绕过了防护。
#[tokio::test]
async fn login_with_foreign_origin_and_legal_referer_is_rejected() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    // 同时带两个头：Origin 外站，Referer 合法
    let request = axum::http::Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header("host", "localhost")
        .header("content-type", "application/json")
        .header("origin", FOREIGN_ORIGIN)
        .header("referer", "http://localhost:5173/admin/login")
        .body(axum::body::Body::from(
            r#"{"username":"jason","password":"JidSite2026"}"#,
        ))
        .expect("请求应当能构造");

    let response = app.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), axum::http::StatusCode::BAD_REQUEST);

    let bytes = http_body_util::BodyExt::collect(response.into_body())
        .await
        .unwrap()
        .to_bytes();
    let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["code"], 10004);
}

// ---------------------------------------------------------------------------
// 读接口不受来源校验影响
// ---------------------------------------------------------------------------

/// `GET /api/setup/status` 带外站 Origin 仍然成功。
///
/// 读接口不该有副作用，不该被来源校验拦下（契约 §4.1）。
#[tokio::test]
async fn setup_status_get_with_foreign_origin_succeeds() {
    let app = create_test_app().await;

    let resp = get_with_origin(&app, "/api/setup/status", FOREIGN_ORIGIN).await;

    assert_eq!(resp.status, axum::http::StatusCode::OK);
    assert_eq!(resp.code(), 0);
    assert_eq!(resp.expect_ok()["initialized"], false);
}

/// `GET /api/site-config` 带外站 Origin 仍然成功。
#[tokio::test]
async fn site_config_get_with_foreign_origin_succeeds() {
    let app = create_test_app().await;
    setup_admin(&app).await;

    let resp = get_with_origin(&app, "/api/site-config", FOREIGN_ORIGIN).await;

    // 未发布时是 404（契约语义），但**不是** 10004 —— 说明来源校验没拦它
    assert_eq!(resp.status, axum::http::StatusCode::NOT_FOUND);
    assert_ne!(
        resp.code(),
        10004,
        "读接口不应被来源校验拦下，实际错误码：{}",
        resp.code()
    );
}

/// `GET /api/auth/me` 带外站 Origin 时按鉴权结果走，不按来源校验走。
///
/// 没有 token 时应当是 `20001`（未登录），不是 `10004`。
#[tokio::test]
async fn auth_me_get_with_foreign_origin_reports_unauthenticated_not_csrf() {
    let app = create_test_app().await;

    let resp = get_with_origin(&app, "/api/auth/me", FOREIGN_ORIGIN).await;

    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
    assert_eq!(resp.code(), 20001);
}

// ---------------------------------------------------------------------------
// 后台写接口同样受保护（防止有人只保护公开接口）
// ---------------------------------------------------------------------------

/// 后台发布接口带外站 Origin 被拒绝。
#[tokio::test]
async fn publish_with_foreign_origin_is_rejected() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = post_with_token_and_origin(
        &app,
        "/api/admin/site-config/publish",
        &token,
        Some(FOREIGN_ORIGIN),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::BAD_REQUEST);
    assert_eq!(resp.code(), 10004);
}

/// 后台保存草稿接口带外站 Origin 被拒绝，且草稿没有落库。
#[tokio::test]
async fn save_draft_with_foreign_origin_is_rejected() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = put_with_token_and_origin(
        &app,
        "/api/admin/site-config",
        &token,
        &json!({"site_name": "被攻击者写入"}),
        Some(FOREIGN_ORIGIN),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::BAD_REQUEST);
    assert_eq!(resp.code(), 10004);
    assert_eq!(
        count_draft_configs(&app).await,
        0,
        "来源校验失败时不应写入草稿"
    );
}

/// 后台登出接口带外站 Origin 被拒绝，且会话仍然有效。
///
/// 登出属于写操作：跨站强制登出也是一种 CSRF（可以打断用户操作）。
#[tokio::test]
async fn logout_with_foreign_origin_is_rejected_and_session_survives() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp =
        post_with_token_and_origin(&app, "/api/auth/logout", &token, Some(FOREIGN_ORIGIN)).await;

    assert_eq!(resp.status, axum::http::StatusCode::BAD_REQUEST);
    assert_eq!(resp.code(), 10004);

    // 会话没被注销，token 还能用
    let after = get_with_token(&app, "/api/auth/me", &token).await;
    assert_eq!(
        after.status,
        axum::http::StatusCode::OK,
        "来源校验失败的登出不应真正注销会话"
    );
}

/// 后台放弃草稿接口带外站 Origin 被拒绝。
#[tokio::test]
async fn reset_draft_with_foreign_origin_is_rejected() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = post_with_token_and_origin(
        &app,
        "/api/admin/site-config/reset",
        &token,
        Some(FOREIGN_ORIGIN),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::BAD_REQUEST);
    assert_eq!(resp.code(), 10004);
}

/// 后台写接口带合法 Origin 时正常放行。
///
/// 与公开写接口的"合法 Origin 必须成功"是同一件事的两面：
/// 白名单内的来源不能被误伤。
#[tokio::test]
async fn admin_write_with_legal_origin_succeeds() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let resp = put_with_token_and_origin(
        &app,
        "/api/admin/site-config",
        &token,
        &json!({"site_name": "合法来源"}),
        Some(TEST_ORIGIN),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::OK);
    assert_eq!(resp.code(), 0);
    assert_eq!(count_draft_configs(&app).await, 1);
}
