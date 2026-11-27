//! 集成测试公共工具。
//!
//! 每个测试用**独立的数据库文件**，测试之间没有顺序依赖。
//!
//! 数据库用 SQLite：本地不依赖外部数据库服务就能跑。
//! 生产环境用外部安装的数据库服务（契约 §五）。

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::Row;
use tower::ServiceExt;

use jid_backend::config::Config;
use jid_backend::state::AppState;

/// 测试用数据库文件计数器，保证每个测试的库文件不同。
static DB_COUNTER: AtomicU32 = AtomicU32::new(0);

/// 测试环境的固定来源。写操作必须带这个 Origin，否则被 CSRF 校验拦下。
pub const TEST_ORIGIN: &str = "http://localhost:5173";

/// 一个隔离的测试环境。
pub struct TestApp {
    pub router: Router,
    /// 本测试专用的数据库文件路径。
    pub db_path: PathBuf,
}

/// 创建一个隔离的测试环境。
///
/// 每个调用都会建一个全新的数据库文件并跑一遍迁移，
/// 所以测试之间不会互相污染。
pub async fn create_test_app() -> TestApp {
    let seq = DB_COUNTER.fetch_add(1, Ordering::SeqCst);
    let db_path = std::env::temp_dir().join(format!(
        "jid-test-{}-{}.db",
        std::process::id(),
        seq
    ));
    let _ = std::fs::remove_file(&db_path);

    let config = test_config(&db_path);
    let pool = jid_backend::db::build_pool(&config.database)
        .await
        .expect("测试数据库应当能连上");

    let dialect = jid_backend::db::detect_dialect(&config.database.url).expect("方言应当可识别");
    jid_backend::db::migrate::run_migrations(&pool, dialect)
        .await
        .expect("迁移应当成功");

    let state = AppState::new(pool, config.clone());
    let router = jid_backend::build_router(&config, state);

    TestApp { router, db_path }
}

/// 构造测试用的配置。
fn test_config(db_path: &Path) -> Config {
    // 测试不依赖外部环境变量：先把两个必填项填上，再覆盖成测试专用值。
    std::env::set_var("DATABASE_URL", "sqlite::memory:");
    std::env::set_var("APP_ORIGIN", TEST_ORIGIN);

    let mut config = Config::from_env().expect("测试配置应当能构造");

    // 覆盖成测试专用值：每个测试一个独立库文件。
    config.database.url = format!("sqlite://{}?mode=rwc", db_path.display());
    config.allowed_origins = vec![TEST_ORIGIN.to_string()];
    config
}

/// 响应结果。
pub struct TestResponse {
    pub status: StatusCode,
    pub body: Value,
    pub headers: axum::http::HeaderMap,
}

impl TestResponse {
    /// 业务错误码。
    pub fn code(&self) -> i64 {
        self.body.get("code").and_then(Value::as_i64).unwrap_or(-1)
    }

    /// 错误文案。
    pub fn message(&self) -> String {
        self.body
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    }

    /// 业务数据。
    pub fn data(&self) -> &Value {
        self.body.get("data").unwrap_or(&Value::Null)
    }

    /// 取数据里的某个字段。
    pub fn data_str(&self, key: &str) -> String {
        self.data()
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    }

    /// 取数据里的某个整数字段。
    pub fn data_i64(&self, key: &str) -> i64 {
        self.data().get(key).and_then(Value::as_i64).unwrap_or(-1)
    }

    /// 取数据里的某个布尔字段。
    pub fn data_bool(&self, key: &str) -> bool {
        self.data()
            .get(key)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    /// 断言成功，并返回业务数据。
    pub fn expect_ok(&self) -> &Value {
        assert_eq!(
            self.code(),
            0,
            "期望成功，实际错误：{} ({})",
            self.message(),
            self.status
        );
        self.data()
    }
}

/// 发一个 GET 请求。
pub async fn get(app: &TestApp, path: &str) -> TestResponse {
    let request = Request::builder()
        .method("GET")
        .uri(path)
        .header("host", "localhost")
        .body(Body::empty())
        .expect("请求应当能构造");

    send(app, request).await
}

/// 发一个带 JSON 体的 POST 请求。
pub async fn post_json(app: &TestApp, path: &str, body: &Value) -> TestResponse {
    let request = Request::builder()
        .method("POST")
        .uri(path)
        .header("host", "localhost")
        .header("content-type", "application/json")
        .header("origin", TEST_ORIGIN)
        .body(Body::from(body.to_string()))
        .expect("请求应当能构造");

    send(app, request).await
}

/// 发一个带 JSON 体的 POST 请求（请求体由调用方拥有）。
///
/// 与 `post_json` 的区别：请求体被 move 进 future，方便并发发起多个请求。
pub async fn post_json_owned(app: &TestApp, path: &str, body: Value) -> TestResponse {
    let request = Request::builder()
        .method("POST")
        .uri(path)
        .header("host", "localhost")
        .header("content-type", "application/json")
        .header("origin", TEST_ORIGIN)
        .body(Body::from(body.to_string()))
        .expect("请求应当能构造");

    send(app, request).await
}

/// 发一个带 JSON 体的 PUT 请求。
pub async fn put_json(app: &TestApp, path: &str, body: &Value) -> TestResponse {
    let request = Request::builder()
        .method("PUT")
        .uri(path)
        .header("host", "localhost")
        .header("content-type", "application/json")
        .header("origin", TEST_ORIGIN)
        .body(Body::from(body.to_string()))
        .expect("请求应当能构造");

    send(app, request).await
}

/// 发一个带 Bearer token 的 GET 请求。
pub async fn get_with_token(app: &TestApp, path: &str, token: &str) -> TestResponse {
    let request = Request::builder()
        .method("GET")
        .uri(path)
        .header("host", "localhost")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .expect("请求应当能构造");

    send(app, request).await
}

/// 发一个带 Bearer token 的 POST 请求。
pub async fn post_with_token(app: &TestApp, path: &str, token: &str) -> TestResponse {
    let request = Request::builder()
        .method("POST")
        .uri(path)
        .header("host", "localhost")
        .header("origin", TEST_ORIGIN)
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .expect("请求应当能构造");

    send(app, request).await
}

/// 发一个带 Bearer token 的 PUT 请求。
pub async fn put_with_token(app: &TestApp, path: &str, token: &str, body: &Value) -> TestResponse {
    let request = Request::builder()
        .method("PUT")
        .uri(path)
        .header("host", "localhost")
        .header("content-type", "application/json")
        .header("origin", TEST_ORIGIN)
        .header("authorization", format!("Bearer {token}"))
        .body(Body::from(body.to_string()))
        .expect("请求应当能构造");

    send(app, request).await
}

/// 发一个带 Cookie 的 GET 请求。
pub async fn get_with_cookie(app: &TestApp, path: &str, token: &str) -> TestResponse {
    let request = Request::builder()
        .method("GET")
        .uri(path)
        .header("host", "localhost")
        .header("cookie", format!("jid_session={token}"))
        .body(Body::empty())
        .expect("请求应当能构造");

    send(app, request).await
}

/// 发一个不带 Origin 头的写请求（用于测 CSRF 拦截）。
pub async fn post_json_without_origin(app: &TestApp, path: &str, body: &Value) -> TestResponse {
    let request = Request::builder()
        .method("POST")
        .uri(path)
        .header("host", "localhost")
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .expect("请求应当能构造");

    send(app, request).await
}

/// 发一个带指定 Origin 的写请求。
///
/// 用于来源校验的专项测试：Origin 可以是白名单内的、外站的、或者别的。
pub async fn post_json_with_origin(
    app: &TestApp,
    path: &str,
    body: &Value,
    origin: Option<&str>,
) -> TestResponse {
    let mut builder = Request::builder()
        .method("POST")
        .uri(path)
        .header("host", "localhost")
        .header("content-type", "application/json");

    if let Some(o) = origin {
        builder = builder.header("origin", o);
    }

    let request = builder
        .body(Body::from(body.to_string()))
        .expect("请求应当能构造");

    send(app, request).await
}

/// 发一个带指定 Referer、不带 Origin 的写请求。
pub async fn post_json_with_referer(
    app: &TestApp,
    path: &str,
    body: &Value,
    referer: Option<&str>,
) -> TestResponse {
    let mut builder = Request::builder()
        .method("POST")
        .uri(path)
        .header("host", "localhost")
        .header("content-type", "application/json");

    if let Some(r) = referer {
        builder = builder.header("referer", r);
    }

    let request = builder
        .body(Body::from(body.to_string()))
        .expect("请求应当能构造");

    send(app, request).await
}

/// 发一个带非法 Origin 的 GET 请求。
///
/// 读接口不该被来源校验拦下（契约 §4.1）。
pub async fn get_with_origin(app: &TestApp, path: &str, origin: &str) -> TestResponse {
    let request = Request::builder()
        .method("GET")
        .uri(path)
        .header("host", "localhost")
        .header("origin", origin)
        .body(Body::empty())
        .expect("请求应当能构造");

    send(app, request).await
}

/// 发一个带 Bearer token 与指定 Origin 的 POST 请求。
pub async fn post_with_token_and_origin(
    app: &TestApp,
    path: &str,
    token: &str,
    origin: Option<&str>,
) -> TestResponse {
    let mut builder = Request::builder()
        .method("POST")
        .uri(path)
        .header("host", "localhost")
        .header("authorization", format!("Bearer {token}"));

    if let Some(o) = origin {
        builder = builder.header("origin", o);
    }

    let request = builder
        .body(Body::empty())
        .expect("请求应当能构造");

    send(app, request).await
}

/// 发一个带 Bearer token 与指定 Origin 的 PUT 请求。
pub async fn put_with_token_and_origin(
    app: &TestApp,
    path: &str,
    token: &str,
    body: &Value,
    origin: Option<&str>,
) -> TestResponse {
    let mut builder = Request::builder()
        .method("PUT")
        .uri(path)
        .header("host", "localhost")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {token}"));

    if let Some(o) = origin {
        builder = builder.header("origin", o);
    }

    let request = builder
        .body(Body::from(body.to_string()))
        .expect("请求应当能构造");

    send(app, request).await
}

/// 发一个带 Bearer token 与指定 Origin 的 DELETE 请求。
pub async fn delete_with_token_and_origin(
    app: &TestApp,
    path: &str,
    token: &str,
    origin: Option<&str>,
) -> TestResponse {
    let mut builder = Request::builder()
        .method("DELETE")
        .uri(path)
        .header("host", "localhost")
        .header("authorization", format!("Bearer {token}"));

    if let Some(o) = origin {
        builder = builder.header("origin", o);
    }

    let request = builder
        .body(Body::empty())
        .expect("请求应当能构造");

    send(app, request).await
}

/// 发一个 PATCH 请求。
pub async fn patch_with_token(
    app: &TestApp,
    path: &str,
    token: &str,
    body: &Value,
) -> TestResponse {
    let request = Request::builder()
        .method("PATCH")
        .uri(path)
        .header("host", "localhost")
        .header("content-type", "application/json")
        .header("origin", TEST_ORIGIN)
        .header("authorization", format!("Bearer {token}"))
        .body(Body::from(body.to_string()))
        .expect("请求应当能构造");

    send(app, request).await
}

/// 发送请求并解析响应。
async fn send(app: &TestApp, request: Request<Body>) -> TestResponse {
    let response = app
        .router
        .clone()
        .oneshot(request)
        .await
        .expect("请求应当能发出");

    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("响应体应当能读取")
        .to_bytes();

    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };

    TestResponse {
        status,
        body,
        headers,
    }
}

/// 初始化管理员并返回 token。
///
/// 供需要登录态的测试用。
pub async fn setup_admin(app: &TestApp) -> String {
    let resp = post_json(
        app,
        "/api/setup/admin",
        &serde_json::json!({
            "username": "jason",
            "password": "JidSite2026",
            "password_confirm": "JidSite2026"
        }),
    )
    .await;

    resp.expect_ok()
        .get("token")
        .and_then(Value::as_str)
        .expect("初始化应当返回 token")
        .to_string()
}

/// 初始化管理员并返回 token，同时用一个自定义用户名。
///
/// 用于"用户名唯一性"这类需要不同账号名的测试。
pub async fn setup_admin_with_username(app: &TestApp, username: &str) -> String {
    let resp = post_json(
        app,
        "/api/setup/admin",
        &serde_json::json!({
            "username": username,
            "password": "JidSite2026",
            "password_confirm": "JidSite2026"
        }),
    )
    .await;

    resp.expect_ok()
        .get("token")
        .and_then(Value::as_str)
        .expect("初始化应当返回 token")
        .to_string()
}

/// 查数据库里的管理员账号数。
///
/// 用于验证"初始化只能做一次"—— 不看接口返回，直接看库里到底有几行。
pub async fn count_admin_accounts(app: &TestApp) -> i64 {
    let pool = jid_backend::db::build_pool(&test_config(&app.db_path).database)
        .await
        .expect("测试数据库应当能连上");

    sqlx::query("SELECT COUNT(*) AS c FROM admin_account")
        .fetch_one(&pool)
        .await
        .expect("查询应当成功")
        .get::<i64, _>("c")
}

/// 查数据库里的会话行数。
pub async fn count_sessions(app: &TestApp) -> i64 {
    let pool = jid_backend::db::build_pool(&test_config(&app.db_path).database)
        .await
        .expect("测试数据库应当能连上");

    sqlx::query("SELECT COUNT(*) AS c FROM admin_session")
        .fetch_one(&pool)
        .await
        .expect("查询应当成功")
        .get::<i64, _>("c")
}

/// 查数据库里的管理员用户名列表（按 id 升序）。
pub async fn list_admin_usernames(app: &TestApp) -> Vec<String> {
    let pool = jid_backend::db::build_pool(&test_config(&app.db_path).database)
        .await
        .expect("测试数据库应当能连上");

    sqlx::query("SELECT username FROM admin_account ORDER BY id")
        .fetch_all(&pool)
        .await
        .expect("查询应当成功")
        .into_iter()
        .map(|r| r.get::<String, _>("username"))
        .collect()
}

/// 查数据库里已发布站点配置的条数。
pub async fn count_published_configs(app: &TestApp) -> i64 {
    let pool = jid_backend::db::build_pool(&test_config(&app.db_path).database)
        .await
        .expect("测试数据库应当能连上");

    sqlx::query("SELECT COUNT(*) AS c FROM site_config WHERE status = 'published'")
        .fetch_one(&pool)
        .await
        .expect("查询应当成功")
        .get::<i64, _>("c")
}

/// 查数据库里草稿站点配置的条数。
pub async fn count_draft_configs(app: &TestApp) -> i64 {
    let pool = jid_backend::db::build_pool(&test_config(&app.db_path).database)
        .await
        .expect("测试数据库应当能连上");

    sqlx::query("SELECT COUNT(*) AS c FROM site_config WHERE status = 'draft'")
        .fetch_one(&pool)
        .await
        .expect("查询应当成功")
        .get::<i64, _>("c")
}

/// 查数据库里登录失败记录的条数。
pub async fn count_login_attempts(app: &TestApp) -> i64 {
    let pool = jid_backend::db::build_pool(&test_config(&app.db_path).database)
        .await
        .expect("测试数据库应当能连上");

    sqlx::query("SELECT COUNT(*) AS c FROM login_attempt")
        .fetch_one(&pool)
        .await
        .expect("查询应当成功")
        .get::<i64, _>("c")
}
