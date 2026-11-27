//! 管理员账号运维操作（改名 / 清账号）的集成测试。
//!
//! 覆盖的是**行为**，不是内部实现：
//! - 改名后新用户名能登录、旧用户名不能登录
//! - 清账号后站点回到「未初始化」，能重新走网页初始化
//! - 清账号**不影响**站点配置
//!
//! 测试库用真实临时文件（`sqlite://<file>?mode=rwc`）—— `:memory:` 每条连接
//! 是独立的库，连接池开多条会连到不同库，测不出真实行为。

use jid_backend::admin_ops::args::Action;
use jid_backend::admin_ops::db_ops;
use jid_backend::services::crypto;

mod common;

use common::{get, post_json};

/// 造一个已初始化的站点，返回 (app, 数据库路径)。
async fn initialized_site() -> (common::TestApp, std::path::PathBuf) {
    let app = common::create_test_app().await;

    let resp = post_json(
        &app,
        "/api/setup/admin",
        &serde_json::json!({
            "username": "oldadmin",
            "password": "JidSite2026",
            "password_confirm": "JidSite2026",
        }),
    )
    .await;
    assert_eq!(resp.code(), 0, "初始化应当成功：{}", resp.message());

    let db_path = app.db_path.clone();
    (app, db_path)
}

/// 打开测试库。
async fn open_db(db_path: &std::path::Path) -> sqlx::SqlitePool {
    let url = format!("sqlite://{}?mode=rwc", db_path.display());
    let opts: sqlx::sqlite::SqliteConnectOptions = url.parse().expect("连接串应当能解析");
    sqlx::SqlitePool::connect_with(opts)
        .await
        .expect("应当能连上测试库")
}

/// 登录并返回响应体。
async fn try_login(app: &common::TestApp, username: &str, password: &str) -> common::TestResponse {
    post_json(
        app,
        "/api/auth/login",
        &serde_json::json!({ "username": username, "password": password }),
    )
    .await
}

#[tokio::test]
async fn rename_account_switches_usable_username() {
    let (app, db_path) = initialized_site().await;
    let pool = open_db(&db_path).await;

    let accounts = db_ops::list_accounts(&pool).await.expect("应当能列出账号");
    assert_eq!(accounts.len(), 1);
    let target = accounts.into_iter().next().expect("已确认非空");

    let hash = crypto::hash_password("JidSite2026").expect("哈希应当成功");
    db_ops::update_account(&pool, &target, &hash, Some("newadmin"))
        .await
        .expect("改名应当成功");

    // 新用户名能登录
    let ok = try_login(&app, "newadmin", "JidSite2026").await;
    assert_eq!(ok.code(), 0, "新用户名应当能登录：{}", ok.message());

    // 旧用户名不能登录
    let bad = try_login(&app, "oldadmin", "JidSite2026").await;
    assert_eq!(bad.code(), 20004, "旧用户名应当登录失败");

    pool.close().await;
}

#[tokio::test]
async fn rename_account_revokes_existing_sessions() {
    let (app, db_path) = initialized_site().await;
    let pool = open_db(&db_path).await;

    // 先登录拿到一个会话
    let login = try_login(&app, "oldadmin", "JidSite2026").await;
    assert_eq!(login.code(), 0);
    let token = login.data_str("token");
    assert!(
        db_ops::count_sessions(&pool, 1)
            .await
            .expect("应当能数会话")
            >= 1
    );

    let accounts = db_ops::list_accounts(&pool).await.expect("应当能列出账号");
    let target = accounts.into_iter().next().expect("已确认非空");
    let hash = crypto::hash_password("JidSite2026").expect("哈希应当成功");

    db_ops::update_account(&pool, &target, &hash, Some("newadmin"))
        .await
        .expect("改名应当成功");

    // 旧会话必须失效 —— 改名等于重置凭据
    assert_eq!(
        db_ops::count_sessions(&pool, target.id)
            .await
            .expect("应当能数会话"),
        0,
        "改名后旧会话应当全部注销"
    );

    // 旧 token 也不能再用了
    // 20005 = TokenInvalid（令牌已不存在）—— 会话被删后查不到，属预期
    let me = common::get_with_token(&app, "/api/auth/me", &token).await;
    assert_eq!(me.code(), 20005, "旧 token 应当失效");

    pool.close().await;
}

#[tokio::test]
async fn clear_account_resets_setup_state() {
    let (app, db_path) = initialized_site().await;
    let pool = open_db(&db_path).await;

    // 清理前：已初始化
    let before = get(&app, "/api/setup/status").await;
    assert!(before.data_bool("initialized"));
    assert_eq!(before.data_str("admin_username"), "oldadmin");

    let accounts = db_ops::list_accounts(&pool).await.expect("应当能列出账号");
    let target = accounts.into_iter().next().expect("已确认非空");

    let outcome = db_ops::clear_account(&pool, &target)
        .await
        .expect("清除应当成功");
    assert!(outcome.sessions >= 1, "应当至少清掉一个会话");

    // 清理后：回到未初始化
    let after = get(&app, "/api/setup/status").await;
    assert!(
        !after.data_bool("initialized"),
        "清账号后站点应当回到未初始化"
    );
    assert!(
        after.data_bool("web_setup_available"),
        "回到未初始化后网页初始化入口应当可用"
    );

    pool.close().await;
}

#[tokio::test]
async fn clear_account_allows_reinitialization() {
    let (app, db_path) = initialized_site().await;
    let pool = open_db(&db_path).await;

    let accounts = db_ops::list_accounts(&pool).await.expect("应当能列出账号");
    let target = accounts.into_iter().next().expect("已确认非空");
    db_ops::clear_account(&pool, &target)
        .await
        .expect("清除应当成功");

    // 能重新走一遍网页初始化
    let resp = post_json(
        &app,
        "/api/setup/admin",
        &serde_json::json!({
            "username": "secondadmin",
            "password": "JidSite2026",
            "password_confirm": "JidSite2026",
        }),
    )
    .await;
    assert_eq!(resp.code(), 0, "应当能重新初始化：{}", resp.message());

    // 新账号能登录
    let login = try_login(&app, "secondadmin", "JidSite2026").await;
    assert_eq!(login.code(), 0, "新账号应当能登录：{}", login.message());

    pool.close().await;
}

#[tokio::test]
async fn clear_account_keeps_site_config() {
    let (app, db_path) = initialized_site().await;
    let pool = open_db(&db_path).await;

    // 先发一份站点配置
    let login = try_login(&app, "oldadmin", "JidSite2026").await;
    let token = login.data_str("token");

    let saved = common::put_with_token(
        &app,
        "/api/admin/site-config",
        &token,
        &serde_json::json!({
            "site_name": "保留我",
            "slogan": "清账号不该影响这里",
            "seo_description": "t",
            "about_md": "正文",
            "email": "",
            "social_links": [],
            "home": { "show_blog": true, "show_drive": true, "blog_count": 5, "drive_count": 5 },
        }),
    )
    .await;
    assert_eq!(saved.code(), 0, "保存草稿应当成功：{}", saved.message());

    let accounts = db_ops::list_accounts(&pool).await.expect("应当能列出账号");
    let target = accounts.into_iter().next().expect("已确认非空");
    db_ops::clear_account(&pool, &target)
        .await
        .expect("清除应当成功");

    // 站点配置还在
    let row: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM site_config")
        .fetch_one(&pool)
        .await
        .expect("应当能查 site_config");
    assert!(row.0 > 0, "清账号不该删掉站点配置");

    pool.close().await;
}

#[tokio::test]
async fn clear_account_clears_login_attempts() {
    let (app, db_path) = initialized_site().await;
    let pool = open_db(&db_path).await;

    // 先制造几条失败记录
    for _ in 0..3 {
        let _ = try_login(&app, "oldadmin", "错误密码").await;
    }
    assert!(
        db_ops::count_login_attempts(&pool, "oldadmin")
            .await
            .expect("应当能数失败记录")
            > 0,
        "应当记录了失败尝试"
    );

    let accounts = db_ops::list_accounts(&pool).await.expect("应当能列出账号");
    let target = accounts.into_iter().next().expect("已确认非空");
    db_ops::clear_account(&pool, &target)
        .await
        .expect("清除应当成功");

    assert_eq!(
        db_ops::count_login_attempts(&pool, "oldadmin")
            .await
            .expect("应当能数失败记录"),
        0,
        "清账号应当清掉登录失败记录 —— 否则新账号会继承旧计数被误锁"
    );

    pool.close().await;
}

#[tokio::test]
async fn update_password_only_keeps_username() {
    let (app, db_path) = initialized_site().await;
    let pool = open_db(&db_path).await;

    let accounts = db_ops::list_accounts(&pool).await.expect("应当能列出账号");
    let target = accounts.into_iter().next().expect("已确认非空");

    let hash = crypto::hash_password("NewPassword2026").expect("哈希应当成功");
    db_ops::update_account(&pool, &target, &hash, None)
        .await
        .expect("改密码应当成功");

    let accounts = db_ops::list_accounts(&pool).await.expect("应当能列出账号");
    assert_eq!(accounts[0].username, "oldadmin", "只改密码不该动用户名");

    // 新密码能登录
    let ok = try_login(&app, "oldadmin", "NewPassword2026").await;
    assert_eq!(ok.code(), 0, "新密码应当能登录：{}", ok.message());

    pool.close().await;
}

#[tokio::test]
async fn args_action_reflects_flags() {
    // 参数解析的行为锁定 —— 与 bin 里的接线解耦
    let clear = jid_backend::admin_ops::args::parse_args(["--clear".to_string()].into_iter())
        .expect("--clear 应当能解析");
    assert_eq!(clear.action(), Action::Clear);

    let rename = jid_backend::admin_ops::args::parse_args(
        [
            "--username".to_string(),
            "old".to_string(),
            "--new-username".to_string(),
            "new".to_string(),
            "--new-password".to_string(),
            "JidSite2026".to_string(),
        ]
        .into_iter(),
    )
    .expect("改名参数应当能解析");
    assert_eq!(
        rename.action(),
        Action::UpdatePassword {
            new_username: Some("new".to_string())
        }
    );
}
