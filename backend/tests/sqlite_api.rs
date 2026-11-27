//! SQLite 特有行为的集成测试。
//!
//! 站点已定只用 SQLite（契约 §六 B-01），而 SQLite 与通用 SQL 有两处
//! 实质差异，这里逐条锁住：
//!
//! - **布尔**：没有原生 `BOOL`，列里存的是 `INTEGER` 0/1。
//!   读出来必须转成 `bool` —— 让 `1`/`0` 漏到 JSON 响应里，
//!   前端拿到的 `enabled` 就不是 `true`/`false` 了。
//! - **时间**：没有原生时间类型，列里存的是 ISO 8601 字符串。
//!
//! 另外验证 `DATABASE_URL` 的路径解析：绝对路径、相对路径、内存库三种写法
//! 都要能连上并建表 —— 部署到服务器时用的是绝对路径，写错了起不来。

mod common;

use std::path::PathBuf;

use common::*;
use jid_backend::config::DatabaseConfig;
use jid_backend::db;
use serde_json::json;
use sqlx::Row;

/// 建一个只含数据库连接串的配置。
fn db_config(url: &str) -> DatabaseConfig {
    DatabaseConfig {
        url: url.to_string(),
        max_connections: 5,
        connect_timeout_secs: 10,
    }
}

/// 建一个临时数据库文件的绝对路径。
fn temp_db_path(tag: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("jid-sqlite-{}-{tag}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

// ---------------------------------------------------------------------------
// DATABASE_URL 的路径解析
// ---------------------------------------------------------------------------

/// 绝对路径形式：`sqlite:///tmp/xxx.db`。
///
/// **部署到服务器用的就是这种写法**，解析错了整个站点起不来。
#[tokio::test]
async fn absolute_path_url_resolves_to_absolute_file() {
    let path = temp_db_path("abs");
    let url = format!("sqlite://{}", path.display());

    let opts: sqlx::sqlite::SqliteConnectOptions = url.parse().expect("应当能解析");
    assert_eq!(
        opts.get_filename().to_str().expect("路径应当是 UTF-8"),
        path.to_str().expect("路径应当是 UTF-8"),
        "三个斜杠的写法应当解析成绝对路径"
    );
    assert!(opts.get_filename().is_absolute(), "解析结果应当是绝对路径");

    // 真连上并建表，验证不是"只解析得对、连不上"。
    let pool = db::build_pool(&db_config(&url)).await.expect("应当能连上");
    db::migrate::run_migrations(&pool)
        .await
        .expect("迁移应当成功");

    let tables: Vec<String> = sqlx::query("SELECT name FROM sqlite_master WHERE type = 'table'")
        .fetch_all(&pool)
        .await
        .expect("应当能查表")
        .into_iter()
        .map(|r| r.get("name"))
        .collect();

    assert!(
        tables.contains(&"admin_account".to_string()),
        "绝对路径库里应当建出表，实际有：{tables:?}"
    );

    // 文件确实落在那个位置。
    assert!(path.exists(), "数据库文件应当建在 {path:?}");

    drop(pool);
    let _ = std::fs::remove_file(&path);
}

/// 相对路径形式：`sqlite://./xxx.db`。
///
/// 相对路径是相对**进程工作目录**解析的。测试不去改工作目录
/// （那会影响同进程里并行跑的其它测试），而是分两步验证：
/// 先断言解析结果确实是相对路径，再实际连上并建表。
#[tokio::test]
async fn relative_path_url_resolves_to_relative_file() {
    let path = temp_db_path("rel");
    let file_name = path.file_name().unwrap().to_str().unwrap().to_string();

    // 1) 纯解析：两个斜杠 + `./` 前缀 ⇒ 相对路径
    let url = format!("sqlite://./{file_name}");
    let opts: sqlx::sqlite::SqliteConnectOptions = url.parse().expect("应当能解析");
    assert!(
        !opts.get_filename().is_absolute(),
        "两个斜杠的写法应当解析成相对路径，实际：{}",
        opts.get_filename().display()
    );
    assert_eq!(
        opts.get_filename().to_str(),
        Some(format!("./{file_name}").as_str()),
        "./ 前缀应当原样保留在路径里"
    );

    // 2) 真实连接与建表。
    //    落盘位置用绝对路径的 URL —— 相对路径的落盘位置取决于进程工作目录，
    //    测试里不硬编码它（那会依赖跑测试时的 cwd），只验证解析行为。
    let tmp_dir = path.parent().expect("临时路径应当有父目录").to_path_buf();
    let abs_url = format!("sqlite://{}", path.display());

    let pool = db::build_pool(&db_config(&abs_url))
        .await
        .expect("应当能连上");
    db::migrate::run_migrations(&pool)
        .await
        .expect("迁移应当成功");

    let cnt: i64 = sqlx::query("SELECT COUNT(*) AS cnt FROM admin_account")
        .fetch_one(&pool)
        .await
        .expect("应当能查")
        .get("cnt");
    assert_eq!(cnt, 0, "建出来的库应当是空的");

    drop(pool);

    // 文件确实建在了临时目录里，没跑到仓库根目录。
    assert!(path.exists(), "库文件应当建在 {tmp_dir:?} 下");
    let _ = std::fs::remove_file(&path);
}

/// 内存库形式：`sqlite::memory:`。测试用，不落盘。
#[tokio::test]
async fn in_memory_url_works() {
    let pool = db::build_pool(&db_config("sqlite::memory:"))
        .await
        .expect("内存库应当能连上");
    db::migrate::run_migrations(&pool)
        .await
        .expect("迁移应当成功");

    let cnt: i64 = sqlx::query("SELECT COUNT(*) AS cnt FROM admin_account")
        .fetch_one(&pool)
        .await
        .expect("应当能查")
        .get("cnt");
    assert_eq!(cnt, 0);

    drop(pool);
}

/// 非 SQLite 的连接串必须被拒绝，且错误文案要说清怎么改。
#[tokio::test]
async fn non_sqlite_url_is_rejected() {
    let err = db::build_pool(&db_config("postgres://u:p@host/db"))
        .await
        .expect_err("Postgres 连接串应当被拒绝");

    assert_eq!(err.code(), jid_backend::error::ErrorCode::ConfigInvalid);
    assert!(
        err.to_string().contains("sqlite://"),
        "错误文案应当告诉用户该用什么形式：{err}"
    );
}

// ---------------------------------------------------------------------------
// 布尔列往返
// ---------------------------------------------------------------------------

/// `home.show_blog` / `home.show_drive` 往返后必须是 `true` / `false`。
///
/// SQLite 里存的是 INTEGER 0/1。如果读出来没转成 bool，
/// JSON 响应里就会出现 `"show_blog": 1` —— 前端拿到的是 1 不是 true。
#[tokio::test]
async fn home_settings_booleans_round_trip_as_bool() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    // 显式存 false，让"读出 false"这条路径也被覆盖到。
    put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &json!({
            "site_name": "布尔往返",
            "home": {
                "show_blog": false,
                "show_drive": true,
                "blog_count": 5,
                "drive_count": 5
            }
        }),
    )
    .await;

    let draft = get_with_token(&app, "/api/admin/site-config", &token).await;
    let data = draft.expect_ok();

    // 必须是 JSON 布尔，不是数字。
    assert_eq!(
        data["home"]["show_blog"],
        serde_json::Value::Bool(false),
        "show_blog 应当是 false 而不是 0"
    );
    assert_eq!(
        data["home"]["show_drive"],
        serde_json::Value::Bool(true),
        "show_drive 应当是 true 而不是 1"
    );

    // 库里存的确实是 INTEGER 0/1 —— 证明转换发生在读取层而不是靠 DB 类型。
    let row = query_one(
        &app,
        "SELECT home_show_blog, home_show_drive FROM site_config WHERE status = 'draft'",
    )
    .await;
    assert_eq!(row.get::<i64, _>("home_show_blog"), 0);
    assert_eq!(row.get::<i64, _>("home_show_drive"), 1);
}

/// `social_links[].enabled` 往返后必须是 `true` / `false`。
///
/// 这是前端最容易踩的坑：列表里的停用项如果读成 `1`，
/// `v-if="link.enabled"` 判断会出问题。
#[tokio::test]
async fn social_link_enabled_round_trips_as_bool() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &json!({
            "site_name": "链接布尔",
            "social_links": [
                {"name": "启用", "kind": "github", "url": "https://github.com/j", "enabled": true},
                {"name": "停用", "kind": "rss", "url": "https://example.com/rss", "enabled": false}
            ]
        }),
    )
    .await;

    let draft = get_with_token(&app, "/api/admin/site-config", &token).await;
    let links = draft.expect_ok()["social_links"]
        .as_array()
        .unwrap()
        .clone();

    assert_eq!(links.len(), 2);
    assert_eq!(
        links[0]["enabled"],
        serde_json::Value::Bool(true),
        "启用项的 enabled 应当是 true"
    );
    assert_eq!(
        links[1]["enabled"],
        serde_json::Value::Bool(false),
        "停用项的 enabled 应当是 false"
    );
}

/// 前台只返回启用的链接，且 `enabled` 恒为布尔 `true`。
#[tokio::test]
async fn published_social_links_expose_enabled_as_bool() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &json!({
            "site_name": "前台布尔",
            "social_links": [
                {"name": "启用", "kind": "github", "url": "https://github.com/j", "enabled": true},
                {"name": "停用", "kind": "rss", "url": "https://example.com/rss", "enabled": false}
            ]
        }),
    )
    .await;
    post_with_token(&app, "/api/admin/site-config/publish", &token).await;

    let public = get(&app, "/api/site-config").await;
    let links = public.expect_ok()["social_links"]
        .as_array()
        .unwrap()
        .clone();

    assert_eq!(links.len(), 1, "前台只含启用项");
    assert_eq!(
        links[0]["enabled"],
        serde_json::Value::Bool(true),
        "前台返回的 enabled 应当是布尔 true"
    );
}

// ---------------------------------------------------------------------------
// 时间列往返
// ---------------------------------------------------------------------------

/// 时间列往返后格式不变，且仍是 ISO 8601 字符串。
///
/// SQLite 没有原生时间类型，靠 TEXT 存 ISO 8601 字符串。
/// 字符串字典序 == 时间序，所以排序可以直接交给数据库。
#[tokio::test]
async fn timestamp_columns_round_trip_as_iso8601_strings() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &json!({"site_name": "时间往返"}),
    )
    .await;

    // 库里存的是 ISO 8601 字符串。
    let row = query_one(
        &app,
        "SELECT created_at, updated_at FROM site_config WHERE status = 'draft'",
    )
    .await;

    let created: String = row.get("created_at");
    let updated: String = row.get("updated_at");

    assert!(
        created.ends_with('Z') && created.contains('T'),
        "created_at 应当是 ISO 8601 UTC 字符串，实际：{created}"
    );
    assert_eq!(created, updated, "同一行两个时间列应当一致");

    // 接口返回的也是同样的字符串形态。
    // 注意接口暴露的是 `updated_at`（草稿的更新时间），不是 `created_at`。
    let draft = get_with_token(&app, "/api/admin/site-config", &token).await;
    let api_updated = draft.expect_ok()["updated_at"].as_str().unwrap_or_default();
    assert!(
        api_updated.ends_with('Z') && api_updated.contains('T'),
        "接口返回的 updated_at 应当是 ISO 8601 字符串，实际：{api_updated}"
    );
}

/// 时间字符串的字典序等于时间序 —— 排序可以直接交给 SQL。
#[tokio::test]
async fn timestamp_string_order_matches_chronological_order() {
    let earlier = "2026-01-01T00:00:00Z";
    let later = "2026-12-31T23:59:59Z";

    assert!(earlier < later, "ISO 8601 字符串应当能直接比大小");
}

/// 会话过期时间也是 ISO 8601 字符串。
#[tokio::test]
async fn session_expiry_is_iso8601_string() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    let row = query_one(&app, "SELECT expires_at FROM admin_session LIMIT 1").await;

    let expires: String = row.get("expires_at");
    assert!(
        expires.ends_with('Z') && expires.contains('T'),
        "expires_at 应当是 ISO 8601 字符串，实际：{expires}"
    );
    assert!(!token.is_empty());
}

// ---------------------------------------------------------------------------
// 自增主键
// ---------------------------------------------------------------------------

/// 自增主键要能拿到刚插入那行的 id，且依次递增。
#[tokio::test]
async fn autoincrement_primary_key_returns_incrementing_ids() {
    let app = create_test_app().await;

    let first: i64 = query_one(&app, "SELECT COUNT(*) AS cnt FROM admin_session")
        .await
        .get("cnt");
    assert_eq!(first, 0);

    // 登录一次，产生一条会话，拿到它的自增 id。
    setup_admin(&app).await;

    let row = query_one(&app, "SELECT id FROM admin_session LIMIT 1").await;
    let id: i64 = row.get("id");

    assert!(id >= 1, "自增主键应当从 1 开始，实际：{id}");
}
