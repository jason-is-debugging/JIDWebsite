//! 集成测试公共工具。
//!
//! 每个测试用**独立的数据库文件**，测试之间没有顺序依赖。
//!
//! 数据库用 SQLite：进程内库，不需要额外装数据库服务。
//! 部署到服务器时用绝对路径的 `DATABASE_URL`（如 `sqlite:///opt/jid/jid.db`）。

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
///
/// 可克隆 —— 并发测试要把同一个环境分给多个任务。
#[derive(Clone)]
pub struct TestApp {
    pub router: Router,
    /// 本测试专用的数据库文件路径。
    pub db_path: PathBuf,
    /// 本测试专用的存储根目录。
    pub storage_dir: PathBuf,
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

    let storage_dir = std::env::temp_dir().join(format!(
        "jid-test-storage-{}-{}",
        std::process::id(),
        seq
    ));
    let _ = std::fs::remove_dir_all(&storage_dir);

    let config = test_config(&db_path, &storage_dir);
    let pool = jid_backend::db::build_pool(&config.database)
        .await
        .expect("测试数据库应当能连上");

    jid_backend::db::migrate::run_migrations(&pool)
        .await
        .expect("迁移应当成功");
    let state = AppState::new(pool, config.clone());
    let router = jid_backend::build_router(&config, state);

    TestApp {
        router,
        db_path,
        storage_dir,
    }
}

/// 构造测试用的配置。
fn test_config(db_path: &Path, storage_dir: &Path) -> Config {
    // 测试不依赖外部环境变量：先把两个必填项填上，再覆盖成测试专用值。
    std::env::set_var("DATABASE_URL", "sqlite::memory:");
    std::env::set_var("APP_ORIGIN", TEST_ORIGIN);

    let mut config = Config::from_env().expect("测试配置应当能构造");

    // 覆盖成测试专用值：每个测试一个独立库文件。
    config.database.url = format!("sqlite://{}?mode=rwc", db_path.display());
    config.allowed_origins = vec![TEST_ORIGIN.to_string()];
    config.storage_dir = storage_dir.to_path_buf();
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

/// 发一个 multipart 上传请求。
///
/// 字段名固定为 `file`。`filename` 可以是任意值 —— 服务端会丢弃它。
pub async fn post_multipart(
    app: &TestApp,
    path: &str,
    token: Option<&str>,
    filename: &str,
    content: &[u8],
    content_type: &str,
) -> TestResponse {
    let boundary = "----jidtestboundary1234";

    let mut body: Vec<u8> = Vec::new();
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        format!(
            "Content-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(format!("Content-Type: {content_type}\r\n\r\n").as_bytes());
    body.extend_from_slice(content);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let mut builder = Request::builder()
        .method("POST")
        .uri(path)
        .header("host", "localhost")
        .header("origin", TEST_ORIGIN)
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        );

    if let Some(t) = token {
        builder = builder.header("authorization", format!("Bearer {t}"));
    }

    let request = builder
        .body(Body::from(body))
        .expect("请求应当能构造");

    send(app, request).await
}

/// 发一个 GET 请求并返回原始字节（用于读二进制响应）。
pub async fn get_bytes(app: &TestApp, path: &str) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let request = Request::builder()
        .method("GET")
        .uri(path)
        .header("host", "localhost")
        .body(Body::empty())
        .expect("请求应当能构造");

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
        .to_bytes()
        .to_vec();

    (status, headers, bytes)
}

/// 一个最小合法 PNG 的字节内容（1×1 像素）。
pub fn tiny_png() -> Vec<u8> {
    png_with_dimensions(1, 1)
}

/// 构造一个 PNG 头部 + IEND 的最小文件，宽高由参数指定。
///
/// **不生成真实像素数据** —— 服务端只读文件头里的 IHDR 宽高，
/// 不解码像素。所以声明多大的尺寸都能用几十字节构造出来，
/// 不必真的造一张 5000×5000 的图。
pub fn png_with_dimensions(width: u32, height: u32) -> Vec<u8> {
    // PNG 魔数 + IHDR + IDAT + IEND。
    let mut out: Vec<u8> = vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, // 魔数
    ];
    // IHDR 块：长度 13 + "IHDR" + 数据 + CRC
    out.extend_from_slice(&[0x00, 0x00, 0x00, 0x0D]);
    out.extend_from_slice(b"IHDR");
    out.extend_from_slice(&width.to_be_bytes()); // 宽
    out.extend_from_slice(&height.to_be_bytes()); // 高
    out.extend_from_slice(&[0x08, 0x06, 0x00, 0x00, 0x00]); // 位深/颜色类型等
    out.extend_from_slice(&[0x1F, 0x15, 0xC4, 0x89]); // CRC（不校验，仅占位）
    // IEND
    out.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
    out.extend_from_slice(b"IEND");
    out.extend_from_slice(&[0xAE, 0x42, 0x60, 0x82]);
    out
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

/// 构造只含数据库连接串的配置。用于测试里直接查库。
fn db_only_config(db_path: &Path) -> Config {
    let mut config = test_config(db_path, &std::env::temp_dir());
    config.database.url = format!("sqlite://{}?mode=rwc", db_path.display());
    config
}

/// 查数据库里的管理员账号数。
///
/// 用于验证"初始化只能做一次"—— 不看接口返回，直接看库里到底有几行。
pub async fn count_admin_accounts(app: &TestApp) -> i64 {
    let pool = jid_backend::db::build_pool(&db_only_config(&app.db_path).database)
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
    let pool = jid_backend::db::build_pool(&db_only_config(&app.db_path).database)
        .await
        .expect("测试数据库应当能连上");

    sqlx::query("SELECT COUNT(*) AS c FROM admin_session")
        .fetch_one(&pool)
        .await
        .expect("查询应当成功")
        .get::<i64, _>("c")
}

/// 把所有会话的过期时间改到过去，模拟"会话已过期"。
///
/// 库里存的是 RFC 3339 字符串，字典序即时间序 ——
/// 写一个明显更早的时间戳即可。
pub async fn expire_all_sessions(app: &TestApp) {
    let pool = jid_backend::db::build_pool(&db_only_config(&app.db_path).database)
        .await
        .expect("测试数据库应当能连上");

    sqlx::query("UPDATE admin_session SET expires_at = '2000-01-01T00:00:00Z'")
        .execute(&pool)
        .await
        .expect("应当能改过期时间");
}

/// 在测试库里跑一条查询，把第一行取出来。
///
/// 用于验证"库里存的东西"与"接口返回的东西"是否一致 ——
/// 布尔列存成 INTEGER 而接口漏出 1/0 这类问题，只有直接查库才看得见。
pub async fn query_one(app: &TestApp, sql: &str) -> sqlx::sqlite::SqliteRow {
    let pool = jid_backend::db::build_pool(&db_only_config(&app.db_path).database)
        .await
        .expect("测试数据库应当能连上");

    sqlx::query(sql)
        .fetch_one(&pool)
        .await
        .expect("查询应当成功")
}

/// 查数据库里的管理员用户名列表（按 id 升序）。
pub async fn list_admin_usernames(app: &TestApp) -> Vec<String> {
    let pool = jid_backend::db::build_pool(&db_only_config(&app.db_path).database)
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
    let pool = jid_backend::db::build_pool(&db_only_config(&app.db_path).database)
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
    let pool = jid_backend::db::build_pool(&db_only_config(&app.db_path).database)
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
    let pool = jid_backend::db::build_pool(&db_only_config(&app.db_path).database)
        .await
        .expect("测试数据库应当能连上");

    sqlx::query("SELECT COUNT(*) AS c FROM login_attempt")
        .fetch_one(&pool)
        .await
        .expect("查询应当成功")
        .get::<i64, _>("c")
}
