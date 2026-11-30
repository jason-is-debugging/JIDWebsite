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
    /// 应用自己的连接池。
    ///
    /// 测试辅助函数**复用这个池**去读写库，不再另开一个 ——
    /// 同一个 SQLite 文件开两个池，WAL 模式转换要抢写锁，
    /// 并行跑时会撞出 SQLITE_BUSY，表现为"数据库连接失败"。
    pub pool: sqlx::SqlitePool,
}

/// 创建一个隔离的测试环境。
///
/// 每个调用都会建一个全新的数据库文件并跑一遍迁移，
/// 所以测试之间不会互相污染。
pub async fn create_test_app() -> TestApp {
    let seq = DB_COUNTER.fetch_add(1, Ordering::SeqCst);
    let db_path = std::env::temp_dir().join(format!("jid-test-{}-{}.db", std::process::id(), seq));
    let _ = std::fs::remove_file(&db_path);

    let storage_dir =
        std::env::temp_dir().join(format!("jid-test-storage-{}-{}", std::process::id(), seq));
    let _ = std::fs::remove_dir_all(&storage_dir);

    let config = test_config(&db_path, &storage_dir);
    let pool = jid_backend::db::build_pool(&config.database)
        .await
        .expect("测试数据库应当能连上");

    jid_backend::db::migrate::run_migrations(&pool)
        .await
        .expect("迁移应当成功");

    // 建 FTS5 全文索引。
    //
    // ⚠️ **必须在 `AppState::new` 之前** —— `AppState::new` 会探测一次
    //    FTS5 是否可用，把结果存进 service。索引没建好时探测仍然成功
    //    （FTS5 是 SQLite 的编译期能力，与表在不在无关），
    //    但建索引失败会让检索查 `article_fts` 时报错。
    jid_backend::services::blog::fts::setup(&pool)
        .await;

    let state = AppState::new(pool.clone(), config.clone());
    let router = jid_backend::build_router(&config, state);

    TestApp {
        router,
        db_path,
        storage_dir,
        pool,
    }
}

/// 构造测试用的配置。
///
/// **不在这里写环境变量** —— 环境变量是进程级全局状态，多个测试并行时
/// 互相改写会串味（一个测试把 `DATABASE_URL` 改成别的，另一个测试
/// 建连接池时读到的就是错的值，导致"数据库连接失败"）。
///
/// 必填的环境变量由 [`init_env`] 在进程启动时一次性设好；
/// 每次调用这里只覆盖 `Config` 的字段。
fn test_config(db_path: &Path, storage_dir: &Path) -> Config {
    init_env();

    let mut config = Config::from_env().expect("测试配置应当能构造");

    // 覆盖成测试专用值：每个测试一个独立库文件。
    config.database.url = format!("sqlite://{}?mode=rwc", db_path.display());
    config.allowed_origins = vec![TEST_ORIGIN.to_string()];
    config.storage_dir = storage_dir.to_path_buf();
    config
}

/// 一次性把必填环境变量设好。
///
/// `Config::from_env()` 要求 `DATABASE_URL` 与 `APP_ORIGIN` 存在。
/// 这里用 `Once` 保证**整个进程只设一次** —— 避免并行测试互相覆盖。
fn init_env() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        std::env::set_var("DATABASE_URL", "sqlite::memory:");
        std::env::set_var("APP_ORIGIN", TEST_ORIGIN);
    });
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
    post_json_with_token(app, path, body, None).await
}

/// 发一个带 JSON 体的 POST 请求，可选带 Bearer token。
pub async fn post_json_with_token(
    app: &TestApp,
    path: &str,
    body: &Value,
    token: Option<&str>,
) -> TestResponse {
    let mut builder = Request::builder()
        .method("POST")
        .uri(path)
        .header("host", "localhost")
        .header("content-type", "application/json")
        .header("origin", TEST_ORIGIN);

    if let Some(t) = token {
        builder = builder.header("authorization", format!("Bearer {t}"));
    }

    let request = builder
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

    let request = builder.body(Body::empty()).expect("请求应当能构造");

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

    let request = builder.body(Body::empty()).expect("请求应当能构造");

    send(app, request).await
}

/// 发一个带 Bearer token 的 DELETE 请求。
///
/// Origin 用测试白名单里的值 —— 写操作要过来源校验。
pub async fn delete_with_token(app: &TestApp, path: &str, token: &str) -> TestResponse {
    let request = Request::builder()
        .method("DELETE")
        .uri(path)
        .header("host", "localhost")
        .header("origin", TEST_ORIGIN)
        .header("authorization", format!("Bearer {token}"))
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
        format!("Content-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\n")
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

    let request = builder.body(Body::from(body)).expect("请求应当能构造");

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
#[allow(dead_code)]
fn db_only_config(db_path: &Path) -> Config {
    let mut config = test_config(db_path, &std::env::temp_dir());
    config.database.url = format!("sqlite://{}?mode=rwc", db_path.display());
    config
}

/// 测试用的连接池。
///
/// **复用应用自己的池** —— 同一个 SQLite 文件另开一个池，
/// WAL 模式转换要抢写锁，并行跑时会撞出 SQLITE_BUSY。
fn pool_of(app: &TestApp) -> sqlx::SqlitePool {
    app.pool.clone()
}

/// 查数据库里的管理员账号数。
///
/// 用于验证"初始化只能做一次"—— 不看接口返回，直接看库里到底有几行。
pub async fn count_admin_accounts(app: &TestApp) -> i64 {
    let pool = pool_of(app);

    sqlx::query("SELECT COUNT(*) AS c FROM admin_account")
        .fetch_one(&pool)
        .await
        .expect("查询应当成功")
        .get::<i64, _>("c")
}

/// 查数据库里的会话行数。
pub async fn count_sessions(app: &TestApp) -> i64 {
    let pool = pool_of(app);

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
    let pool = pool_of(app);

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
    let pool = pool_of(app);

    sqlx::query(sql)
        .fetch_one(&pool)
        .await
        .expect("查询应当成功")
}

/// 查数据库里的管理员用户名列表（按 id 升序）。
pub async fn list_admin_usernames(app: &TestApp) -> Vec<String> {
    let pool = pool_of(app);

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
    let pool = pool_of(app);

    sqlx::query("SELECT COUNT(*) AS c FROM site_config WHERE status = 'published'")
        .fetch_one(&pool)
        .await
        .expect("查询应当成功")
        .get::<i64, _>("c")
}

/// 查数据库里草稿站点配置的条数。
pub async fn count_draft_configs(app: &TestApp) -> i64 {
    let pool = pool_of(app);

    sqlx::query("SELECT COUNT(*) AS c FROM site_config WHERE status = 'draft'")
        .fetch_one(&pool)
        .await
        .expect("查询应当成功")
        .get::<i64, _>("c")
}

/// 查数据库里登录失败记录的条数。
pub async fn count_login_attempts(app: &TestApp) -> i64 {
    let pool = pool_of(app);

    sqlx::query("SELECT COUNT(*) AS c FROM login_attempt")
        .fetch_one(&pool)
        .await
        .expect("查询应当成功")
        .get::<i64, _>("c")
}

// ---- 网盘测试夹具 ----

/// 网盘测试树的节点 ID。
///
/// 对应契约数据模型文档 §4.3.8 的 12 节点测试树 —— 覆盖全部五种继承场景。
/// ID 固定，因为迁移里插入的根节点就是 `id=1`，后续节点按插入顺序自增。
pub mod drive_ids {
    /// 根目录。`permission = public`。
    pub const ROOT: i64 = 1;
    /// `media`，`public`。
    pub const MEDIA: i64 = 2;
    /// `images`，`inherit` —— 父级 public → 生效 public。
    pub const IMAGES: i64 = 3;
    /// `secret`，`private` —— 自身 private。
    pub const SECRET: i64 = 4;
    /// `hidden`，`inherit` —— 祖先链无 private → 生效 public。
    pub const HIDDEN: i64 = 5;
    /// `deep`，`private`。
    pub const DEEP: i64 = 6;
    /// `free`，`inherit` —— 全链 inherit → 回落 public（默认）。
    pub const FREE: i64 = 7;
    /// `a.png`，`public`，父为 `media`（public）→ 生效 public。
    pub const A_PNG: i64 = 12;
    /// `b.png`，`inherit`，祖父 `media`（public）→ 生效 public。
    pub const B_PNG: i64 = 13;
    /// `c.png`，`public`，父 `secret`（private）→ **被父阻断**。
    pub const C_PNG: i64 = 14;
    /// `d.png`，`public`，祖父 `deep`（private）→ **被祖父阻断**。
    pub const D_PNG: i64 = 15;
}

/// 在测试库里建出契约 §4.3.8 的 12 节点测试树。
///
/// 直接写库（不走接口）—— 这样才能造出"自身标 public 但被 private 祖先阻断"
/// 这类**接口层面造不出来**的组合（组合 4 与组合 5）。
///
/// 磁盘目录同步建出来，保证下载类接口能真的读到文件。
pub async fn seed_drive_tree(app: &TestApp) {
    let pool = pool_of(app);

    // (id, parent_id, name, kind, path, permission)
    let nodes: &[SeedDriveNode] = &[
        SeedDriveNode::new(1, None, "根目录", "dir", "", "public"),
        SeedDriveNode::new(2, Some(1), "media", "dir", "media", "public"),
        SeedDriveNode::new(3, Some(2), "images", "dir", "media/images", "inherit"),
        SeedDriveNode::new(4, Some(2), "secret", "dir", "media/secret", "private"),
        SeedDriveNode::new(5, Some(2), "hidden", "dir", "media/hidden", "inherit"),
        SeedDriveNode::new(6, Some(5), "deep", "dir", "media/hidden/deep", "private"),
        SeedDriveNode::new(7, Some(1), "free", "dir", "free", "inherit"),
        SeedDriveNode::new(12, Some(2), "a.png", "file", "media/a.png", "public"),
        SeedDriveNode::new(
            13,
            Some(3),
            "b.png",
            "file",
            "media/images/b.png",
            "inherit",
        ),
        SeedDriveNode::new(14, Some(4), "c.png", "file", "media/secret/c.png", "public"),
        SeedDriveNode::new(
            15,
            Some(6),
            "d.png",
            "file",
            "media/hidden/deep/d.png",
            "public",
        ),
    ];

    for node in nodes {
        // 根节点由迁移插入（`INSERT OR IGNORE`），这里用同样的语义 ——
        // 重复执行这个夹具不会因为主键冲突而失败。
        sqlx::query(
            "INSERT OR IGNORE INTO drive_node \
             (id, parent_id, name, kind, path, size, mime, permission, sort_order, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, 0, NULL, ?, 0, '2026-11-27T00:00:00Z', '2026-11-27T00:00:00Z')",
        )
        .bind(node.id)
        .bind(node.parent_id)
        .bind(node.name)
        .bind(node.kind)
        .bind(node.path)
        .bind(node.permission)
        .execute(&pool)
        .await
        .expect("插入测试节点应当成功");
    }

    // 磁盘目录同步建出来。
    let drive_root = app.storage_dir.join("drive");
    for node in nodes {
        if node.kind != "dir" {
            continue;
        }
        let dir = if node.path.is_empty() {
            drive_root.clone()
        } else {
            drive_root.join(node.path)
        };
        std::fs::create_dir_all(&dir).expect("创建测试目录应当成功");
    }
}

/// 网盘测试树的一个节点。
///
/// 用具名结构体而不是元组 —— 六元组太长了，读代码时得数位置。
pub struct SeedDriveNode {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub name: &'static str,
    pub kind: &'static str,
    pub path: &'static str,
    pub permission: &'static str,
}

impl SeedDriveNode {
    pub const fn new(
        id: i64,
        parent_id: Option<i64>,
        name: &'static str,
        kind: &'static str,
        path: &'static str,
        permission: &'static str,
    ) -> Self {
        Self {
            id,
            parent_id,
            name,
            kind,
            path,
            permission,
        }
    }
}

/// 在测试库里写一个文件节点，并落盘。
///
/// 用于测下载 / 内联预览这类需要磁盘上有真实内容的场景。
pub async fn seed_drive_file(
    app: &TestApp,
    id: i64,
    parent_id: i64,
    name: &str,
    path: &str,
    permission: &str,
    content: &[u8],
) {
    let pool = pool_of(app);

    sqlx::query(
        "INSERT INTO drive_node \
         (id, parent_id, name, kind, path, size, mime, permission, sort_order, created_at, updated_at) \
         VALUES (?, ?, ?, 'file', ?, ?, 'text/plain', ?, 0, '2026-11-27T00:00:00Z', '2026-11-27T00:00:00Z')",
    )
    .bind(id)
    .bind(parent_id)
    .bind(name)
    .bind(path)
    .bind(content.len() as i64)
    .bind(permission)
    .execute(&pool)
    .await
    .expect("插入测试文件节点应当成功");

    let abs = app.storage_dir.join("drive").join(path);
    if let Some(parent) = abs.parent() {
        std::fs::create_dir_all(parent).expect("创建父目录应当成功");
    }
    std::fs::write(&abs, content).expect("写入测试文件应当成功");
}

/// 查库里的 `drive_node` 行数。
pub async fn count_drive_nodes(app: &TestApp) -> i64 {
    let pool = pool_of(app);

    sqlx::query("SELECT COUNT(*) AS c FROM drive_node")
        .fetch_one(&pool)
        .await
        .expect("查询应当成功")
        .get::<i64, _>("c")
}

/// 直接改库里某个节点的权限标记。
///
/// 用于构造接口层面造不出的权限组合。
pub async fn set_drive_permission_in_db(app: &TestApp, id: i64, permission: &str) {
    let pool = pool_of(app);

    sqlx::query("UPDATE drive_node SET permission = ? WHERE id = ?")
        .bind(permission)
        .bind(id)
        .execute(&pool)
        .await
        .expect("更新权限应当成功");
}

// ---- 博客测试夹具 ----

/// 博客测试用的文章数据。
///
/// 直接写库（不走接口）—— 这样才能造出"草稿 + 私有 + 公开"混合的组合，
/// 用来验证明细接口对访客的可见性过滤。
pub struct SeedArticle {
    pub id: i64,
    pub title: &'static str,
    pub slug: &'static str,
    pub summary: &'static str,
    pub content_md: &'static str,
    pub category_id: Option<i64>,
    pub visibility: &'static str,
    pub is_top: bool,
    pub view_count: i64,
    /// 发布时间。`None` = 还没公开过。
    pub published_at: Option<&'static str>,
    pub revision: i64,
}

impl SeedArticle {
    pub const fn new(
        id: i64,
        title: &'static str,
        slug: &'static str,
        visibility: &'static str,
    ) -> Self {
        Self {
            id,
            title,
            slug,
            summary: "摘要",
            content_md: "# 正文\n\n这是文章正文。",
            category_id: None,
            visibility,
            is_top: false,
            view_count: 0,
            published_at: Some("2026-11-20T09:30:00Z"),
            revision: 1,
        }
    }

    pub const fn with(mut self, category_id: i64) -> Self {
        self.category_id = Some(category_id);
        self
    }

    pub const fn with_top(mut self) -> Self {
        self.is_top = true;
        self
    }

    pub const fn with_views(mut self, count: i64) -> Self {
        self.view_count = count;
        self
    }

    pub const fn with_published_at(mut self, at: Option<&'static str>) -> Self {
        self.published_at = at;
        self
    }

    pub const fn with_content(mut self, content: &'static str) -> Self {
        self.content_md = content;
        self
    }

    pub const fn with_summary(mut self, summary: &'static str) -> Self {
        self.summary = summary;
        self
    }
}

/// 在测试库里写入一批文章。
pub async fn seed_articles(app: &TestApp, articles: &[SeedArticle]) {
    let pool = pool_of(app);

    for a in articles {
        sqlx::query(
            "INSERT OR REPLACE INTO article
             (id, title, slug, summary, content_md, cover_node_id, cover_url, category_id,
              visibility, is_top, view_count, published_at, source, revision, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, NULL, NULL, ?, ?, ?, ?, ?, 'editor', ?, '2026-11-19T14:02:00Z', '2026-11-20T09:30:00Z')",
        )
        .bind(a.id)
        .bind(a.title)
        .bind(a.slug)
        .bind(a.summary)
        .bind(a.content_md)
        .bind(a.category_id)
        .bind(a.visibility)
        .bind(if a.is_top { 1i64 } else { 0i64 })
        .bind(a.view_count)
        .bind(a.published_at)
        .bind(a.revision)
        .execute(&pool)
        .await
        .expect("插入测试文章应当成功");
    }
}

/// 写入一个分类。
pub async fn seed_category(app: &TestApp, id: i64, name: &str, slug: &str, sort_order: i32) {
    let pool = pool_of(app);

    sqlx::query(
        "INSERT OR REPLACE INTO category
         (id, name, slug, description, sort_order, cover_node_id, created_at, updated_at)
         VALUES (?, ?, ?, NULL, ?, NULL, '2026-11-19T00:00:00Z', '2026-11-19T00:00:00Z')",
    )
    .bind(id)
    .bind(name)
    .bind(slug)
    .bind(sort_order)
    .execute(&pool)
    .await
    .expect("插入测试分类应当成功");
}

/// 写入一个标签。
pub async fn seed_tag(app: &TestApp, id: i64, name: &str, slug: &str) {
    let pool = pool_of(app);

    sqlx::query(
        "INSERT OR REPLACE INTO tag (id, name, slug, color, created_at, updated_at)
         VALUES (?, ?, ?, 'default', '2026-11-19T00:00:00Z', '2026-11-19T00:00:00Z')",
    )
    .bind(id)
    .bind(name)
    .bind(slug)
    .execute(&pool)
    .await
    .expect("插入测试标签应当成功");
}

/// 绑定文章与标签。
pub async fn bind_article_tag(app: &TestApp, article_id: i64, tag_id: i64) {
    let pool = pool_of(app);

    sqlx::query("INSERT OR IGNORE INTO article_tag (post_id, tag_id) VALUES (?, ?)")
        .bind(article_id)
        .bind(tag_id)
        .execute(&pool)
        .await
        .expect("绑定标签应当成功");
}

/// 查库里某篇文章的可见性。
pub async fn article_visibility(app: &TestApp, id: i64) -> String {
    let row = sqlx::query("SELECT visibility FROM article WHERE id = ?")
        .bind(id)
        .fetch_one(&pool_of(app))
        .await
        .expect("查询应当成功");

    row.get::<String, _>("visibility")
}

/// 查库里某篇文章的版本号。
pub async fn article_revision(app: &TestApp, id: i64) -> i64 {
    let row = sqlx::query("SELECT revision FROM article WHERE id = ?")
        .bind(id)
        .fetch_one(&pool_of(app))
        .await
        .expect("查询应当成功");

    row.get::<i64, _>("revision")
}

/// 查库里某篇文章的发布时间。
pub async fn article_published_at(app: &TestApp, id: i64) -> Option<String> {
    let row = sqlx::query("SELECT published_at FROM article WHERE id = ?")
        .bind(id)
        .fetch_one(&pool_of(app))
        .await
        .expect("查询应当成功");

    row.get::<Option<String>, _>("published_at")
}

/// 查库里某篇文章的分类。
pub async fn article_category_id(app: &TestApp, id: i64) -> Option<i64> {
    let row = sqlx::query("SELECT category_id FROM article WHERE id = ?")
        .bind(id)
        .fetch_one(&pool_of(app))
        .await
        .expect("查询应当成功");

    row.get::<Option<i64>, _>("category_id")
}

/// 查库里某篇文章的阅读量。
pub async fn article_view_count(app: &TestApp, id: i64) -> i64 {
    let row = sqlx::query("SELECT view_count FROM article WHERE id = ?")
        .bind(id)
        .fetch_one(&pool_of(app))
        .await
        .expect("查询应当成功");

    row.get::<i64, _>("view_count")
}

/// 查库里某篇文章绑定的标签 ID 列表。
pub async fn article_tag_ids(app: &TestApp, id: i64) -> Vec<i64> {
    let rows = sqlx::query("SELECT tag_id FROM article_tag WHERE post_id = ? ORDER BY tag_id")
        .bind(id)
        .fetch_all(&pool_of(app))
        .await
        .expect("查询应当成功");

    rows.iter().map(|r| r.get::<i64, _>("tag_id")).collect()
}

/// 查库里某篇文章的封面节点 ID。
pub async fn article_cover_node_id(app: &TestApp, id: i64) -> Option<i64> {
    let row = sqlx::query("SELECT cover_node_id FROM article WHERE id = ?")
        .bind(id)
        .fetch_one(&pool_of(app))
        .await
        .expect("查询应当成功");

    row.get::<Option<i64>, _>("cover_node_id")
}

/// 查库里的文章数。
pub async fn count_articles(app: &TestApp) -> i64 {
    let row = sqlx::query("SELECT COUNT(*) AS c FROM article")
        .fetch_one(&pool_of(app))
        .await
        .expect("查询应当成功");

    row.get::<i64, _>("c")
}

/// 查库里的分类数。
pub async fn count_categories(app: &TestApp) -> i64 {
    let row = sqlx::query("SELECT COUNT(*) AS c FROM category")
        .fetch_one(&pool_of(app))
        .await
        .expect("查询应当成功");

    row.get::<i64, _>("c")
}

/// 查库里的标签数。
pub async fn count_tags(app: &TestApp) -> i64 {
    let row = sqlx::query("SELECT COUNT(*) AS c FROM tag")
        .fetch_one(&pool_of(app))
        .await
        .expect("查询应当成功");

    row.get::<i64, _>("c")
}

/// 查库里某篇文章的别名。
pub async fn article_slug(app: &TestApp, id: i64) -> String {
    let row = sqlx::query("SELECT slug FROM article WHERE id = ?")
        .bind(id)
        .fetch_one(&pool_of(app))
        .await
        .expect("查询应当成功");

    row.get::<String, _>("slug")
}

// ---- 博客测试用的带认证请求助手 ----
//
// 命名与已有的 `*_with_token` 保持一致，但更短 ——
// 博客测试文件里要写很多带认证的请求，短名字读起来更清楚。

/// 带 Bearer token 的 GET 请求。`auth_get` 的别名。
pub async fn auth_get(app: &TestApp, token: &str, path: &str) -> TestResponse {
    get_with_token(app, path, token).await
}

/// 带 Bearer token 的 POST 请求（带 JSON 体）。
pub async fn auth_post_json(
    app: &TestApp,
    token: &str,
    path: &str,
    body: Value,
) -> TestResponse {
    post_json_with_token(app, path, &body, Some(token)).await
}

/// 带 Bearer token 的 POST 请求（无请求体）。
pub async fn auth_post(app: &TestApp, token: &str, path: &str) -> TestResponse {
    post_with_token(app, path, token).await
}

/// 带 Bearer token 的 PUT 请求（带 JSON 体）。
pub async fn auth_put_json(
    app: &TestApp,
    token: &str,
    path: &str,
    body: Value,
) -> TestResponse {
    put_with_token(app, path, token, &body).await
}

/// 带 Bearer token 的 DELETE 请求。
pub async fn auth_delete(app: &TestApp, token: &str, path: &str) -> TestResponse {
    delete_with_token(app, path, token).await
}

/// 不带认证的 DELETE 请求。
///
/// token 传空串即不带 `Authorization` 头 —— 用来验权限。
pub async fn delete(app: &TestApp, token: &str, path: &str) -> TestResponse {
    delete_with_token(app, path, token).await
}

/// 不带认证的 PUT 请求（带 JSON 体）。
///
/// 用来验权限 —— 走 CSRF 中间件但不带 `Authorization` 头。
pub async fn put_json_no_token(app: &TestApp, path: &str, body: &Value) -> TestResponse {
    put_json(app, path, body).await
}

/// 带访客去重 cookie 的 GET 请求。
///
/// 用来验证阅读量去重 —— 不同 cookie 应当算成不同访客。
///
/// ⚠️ **cookie 名是 `post_view`** —— 与 service 层读的名字一致。
pub async fn get_with_visitor_cookie(
    app: &TestApp,
    path: &str,
    cookie_value: &str,
) -> TestResponse {
    let request = Request::builder()
        .method("GET")
        .uri(path)
        .header("host", "localhost")
        .header("origin", TEST_ORIGIN)
        .header("cookie", format!("post_view={cookie_value}"))
        .body(Body::empty())
        .expect("请求应当能构造");

    send(app, request).await
}
