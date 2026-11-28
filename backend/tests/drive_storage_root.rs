//! 网盘存储根自建的集成测试。
//!
//! **背景**：真实部署时 `STORAGE_DIR/drive/` 并不存在。
//! 网盘的存储根必须由服务端在启动时建出来 ——
//! 否则管理员第一次建目录就会撞 500（`No such file or directory`）。
//!
//! **为什么单独一个文件**：`tests/common/mod.rs` 的 `TestApp` 给所有测试
//! 预先建好了存储目录，**永远走不到 `create_dir_all` 那条路径**。
//! 集成测试环境与生产环境的这个差异，正是这个 bug 能躲过 572 个测试的原因。
//!
//! 所以这里**不**用 `TestApp`，而是自建一个「全新环境」：
//! 存储目录完全不存在，跑一遍启动准备，断言目录被建出来。

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use jid_backend::config::Config;
use jid_backend::services::drive_storage;
use jid_backend::state::AppState;

/// 环境计数器，保证并行测试互不干扰。
static ENV_COUNTER: AtomicU32 = AtomicU32::new(0);

/// 一次性把必填环境变量设好。
///
/// `Config::from_env()` 要求 `DATABASE_URL` 与 `APP_ORIGIN` 存在。
/// 用 `Once` 保证**整个进程只设一次** —— 避免并行测试互相覆盖。
///
/// **不读 `.env` 文件** —— 测试配置必须是确定的，不能受开发者本地环境影响。
fn init_env() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        std::env::set_var("DATABASE_URL", "sqlite::memory:");
        std::env::set_var("APP_ORIGIN", "http://localhost:5173");
    });
}

/// 一个「全新部署」的环境。
///
/// 关键点：**存储目录完全不存在**，也不预先建出 `drive/` 子目录。
struct FreshEnv {
    /// 存储根（`STORAGE_DIR`）。调用前它不存在。
    storage_dir: PathBuf,
    /// 数据库文件路径。
    db_path: PathBuf,
    pool: sqlx::SqlitePool,
    state: AppState,
}

impl FreshEnv {
    /// 造一个全新的环境。存储目录**不创建**。
    async fn create() -> Self {
        init_env();

        let seq = ENV_COUNTER.fetch_add(1, Ordering::SeqCst);
        let tag = format!("jid-fresh-{}-{}-{}", std::process::id(), seq, nanoid());

        let base = std::env::temp_dir().join(&tag);
        let _ = std::fs::remove_dir_all(&base);

        // 存储目录**不存在** —— 这是本测试的全部意义。
        let storage_dir = base.join("storage");

        // 数据库文件放在独立目录：SQLite 不会自动建父目录，
        // 建父目录这个动作不能顺手把 storage 目录也建出来。
        let db_dir = base.join("db");
        std::fs::create_dir_all(&db_dir).expect("创建数据库目录应当成功");
        let db_path = db_dir.join("jid.db");

        let mut config = Config::from_env().expect("测试配置应当能构造");
        config.database.url = format!("sqlite://{}?mode=rwc", db_path.display());
        config.storage_dir = storage_dir.clone();

        let pool = jid_backend::db::build_pool(&config.database)
            .await
            .expect("测试数据库应当能连上");
        jid_backend::db::migrate::run_migrations(&pool)
            .await
            .expect("迁移应当成功");

        let state = AppState::new(pool.clone(), config);

        Self {
            storage_dir,
            db_path,
            pool,
            state,
        }
    }

    /// 网盘存储根的实际路径（`STORAGE_DIR/drive/`）。
    fn drive_root(&self) -> PathBuf {
        drive_storage::drive_root(&self.storage_dir)
    }

    /// 清理临时文件。
    fn cleanup(&self) {
        if let Some(base) = self.storage_dir.parent() {
            let _ = std::fs::remove_dir_all(base);
        }
        let _ = std::fs::remove_file(&self.db_path);
    }
}

/// 随机后缀，避免同一进程内多次造环境时撞名。
fn nanoid() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{nanos:x}")
}

// ============================================================
// 存储根自建
// ============================================================

/// 存储目录不存在时，`ensure_ready` 要把它建出来。
///
/// 这是这个 bug 的直接回归测试：
/// 修复前 `ensure_ready` 从没被调用，`STORAGE_DIR/drive/` 永远不存在，
/// 管理员第一次建目录必然 500。
#[tokio::test]
async fn ensure_ready_creates_drive_storage_root_on_fresh_deployment() {
    let env = FreshEnv::create().await;

    // 前置条件：存储根不存在 —— 模拟全新服务器。
    assert!(
        !env.drive_root().exists(),
        "测试前提：网盘存储根应当不存在，实际：{}",
        env.drive_root().display()
    );
    assert!(!env.storage_dir.exists(), "测试前提：存储根本身应当不存在");

    env.state
        .drive_service()
        .ensure_ready()
        .await
        .expect("ensure_ready 应当成功");

    assert!(
        env.drive_root().is_dir(),
        "网盘存储根应当被创建：{}",
        env.drive_root().display()
    );

    env.cleanup();
}

/// 存储根路径必须是 `STORAGE_DIR/drive/`，不是 `STORAGE_DIR/` 本身。
///
/// 路径口径写错了，管理员的文件会散落到存储根的另一处，
/// 巡检工具与备份脚本都会找错地方。
#[tokio::test]
async fn drive_storage_root_is_storage_dir_slash_drive() {
    let env = FreshEnv::create().await;

    env.state
        .drive_service()
        .ensure_ready()
        .await
        .expect("ensure_ready 应当成功");

    assert_eq!(env.drive_root(), env.storage_dir.join("drive"));

    env.cleanup();
}

/// 重复调用 `ensure_ready` 应当幂等 —— 不报错，也不重复建根节点。
///
/// 每次重启都会调用它，重启不能刷出一堆根节点。
#[tokio::test]
async fn ensure_ready_is_idempotent_across_restarts() {
    let env = FreshEnv::create().await;

    let first = env
        .state
        .drive_service()
        .ensure_ready()
        .await
        .expect("首次 ensure_ready 应当成功");
    let second = env
        .state
        .drive_service()
        .ensure_ready()
        .await
        .expect("重复 ensure_ready 应当成功");

    assert_eq!(first, second, "两次调用应当返回同一个根节点 id");

    let root_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM drive_node WHERE parent_id IS NULL")
            .fetch_one(&env.pool)
            .await
            .expect("查询应当成功");
    assert_eq!(root_count, 1, "库里应当只有一个根节点");

    env.cleanup();
}

/// 存储根建出来后，管理员能立刻建目录 —— 不再撞 500。
///
/// 这是从「用户视角」锁住 bug：修复前这一步返回 500。
#[tokio::test]
async fn admin_can_create_directory_right_after_ensure_ready() {
    let env = FreshEnv::create().await;

    env.state
        .drive_service()
        .ensure_ready()
        .await
        .expect("ensure_ready 应当成功");

    // 直接走 service 层建目录 —— handler 的路由装配与本 bug 无关，
    // 关键是磁盘层不再报 "No such file or directory"。
    let root_id = env
        .state
        .drive_service()
        .ensure_ready()
        .await
        .expect("应当成功");

    let created = env
        .state
        .drive_service()
        .create_dir(root_id, "media")
        .await
        .expect("建目录应当成功");

    let on_disk = env.drive_root().join("media");
    assert!(on_disk.is_dir(), "目录应当真的落盘：{}", on_disk.display());

    // 数据库里也应当有这条记录。
    let path: String = sqlx::query_scalar("SELECT path FROM drive_node WHERE id = ?")
        .bind(created.id)
        .fetch_one(&env.pool)
        .await
        .expect("查询应当成功");
    assert_eq!(path, "media");

    env.cleanup();
}

/// 存储根**建不出来**时，`ensure_ready` 必须报错 —— 不能静默成功。
///
/// 磁盘不可写还带着坏状态跑起来，管理员第一次建目录才会撞 500，
/// 那时错误现场早就跑到请求日志里了。启动阶段就该失败。
#[tokio::test]
async fn ensure_ready_fails_when_storage_root_cannot_be_created() {
    let env = FreshEnv::create().await;

    // 把存储根占成一个普通文件 —— `create_dir_all` 必然失败。
    std::fs::create_dir_all(env.storage_dir.parent().expect("应当有父目录"))
        .expect("创建父目录应当成功");
    std::fs::write(&env.storage_dir, b"not a directory").expect("应当能写测试文件");

    let err = env
        .state
        .drive_service()
        .ensure_ready()
        .await
        .expect_err("应当失败");

    assert_eq!(err.code(), jid_backend::error::ErrorCode::InternalError);

    env.cleanup();
}

// ============================================================
// 存储根的路径口径
// ============================================================

/// `drive_root` 就是 `STORAGE_DIR/drive/`，不多不少。
#[tokio::test]
async fn drive_root_helper_appends_drive_subdir() {
    let root = drive_storage::drive_root(std::path::Path::new("/opt/jid/storage"));
    assert_eq!(root, PathBuf::from("/opt/jid/storage/drive"));
}
