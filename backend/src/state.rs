//! 应用状态。
//!
//! 装着连接池、配置与各个 service。service 层在这里构造并共享。

use sqlx::SqlitePool;

use crate::config::Config;
use crate::services::{
    auth::AuthService, blog::BlogService, config_service::SiteConfigService, drive::DriveService,
    media_ref::MediaRefService, setup::SetupService,
};

/// 全局应用状态。
#[derive(Clone)]
pub struct AppState {
    pool: SqlitePool,
    config: Config,
    setup: SetupService,
    auth: AuthService,
    site_config: SiteConfigService,
    drive: DriveService,
    blog: BlogService,
}

impl AppState {
    /// 用连接池与配置构造状态。
    ///
    /// **FTS5 的可用性在构造时探测** —— `sqlx::SqlitePool` 是 `Clone` 且
    /// 探测是一次同步查询（`pragma_module_list`），不需要异步上下文。
    ///
    /// 探测结果存进 service，搜索时按标志走 FTS5 或 LIKE。
    pub fn new(pool: SqlitePool, config: Config) -> Self {
        let setup = SetupService::new(pool.clone());
        let auth = AuthService::new(pool.clone(), config.clone());
        let media_ref = MediaRefService::new(pool.clone());
        let drive = DriveService::new(
            pool.clone(),
            config.storage_dir.clone(),
            config.drive_upload_max_size,
            media_ref.clone(),
        );
        // 站点配置要解析 Logo 的网盘节点引用 —— 依赖 drive 服务。
        let site_config = SiteConfigService::new(pool.clone(), drive.clone(), media_ref.clone());

        // 博客服务。FTS5 可用性在这里探测。
        //
        // ⚠️ **探测是同步的** —— `AppState::new` 被 lib.rs 与集成测试共用，
        //    改成异步会动到阶段一二的调用点。
        //
        //    `probe_fts5` 走 `spawn_blocking` 拿一个独立线程去查，
        //    这样在运行时内部调用也不会 panic（`block_in_place` 要求多线程运行时，
        //    在 `current_thread` 运行时里会直接 panic）。
        let fts_available = probe_fts5_blocking(&pool);

        let media_ref = MediaRefService::new(pool.clone());
        let blog = BlogService::new(
            pool.clone(),
            fts_available,
            config.visitor_salt.clone(),
            config.trusted_proxies.clone(),
            media_ref.clone(),
        );

        Self {
            pool,
            config,
            setup,
            auth,
            site_config,
            drive,
            blog,
        }
    }

    /// 数据库连接池。
    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    /// 应用配置。
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// 初始化相关服务。
    pub fn setup_service(&self) -> &SetupService {
        &self.setup
    }

    /// 认证会话服务。
    pub fn auth_service(&self) -> &AuthService {
        &self.auth
    }

    /// 站点配置服务。
    pub fn site_config_service(&self) -> &SiteConfigService {
        &self.site_config
    }

    /// 网盘服务。
    pub fn drive_service(&self) -> &DriveService {
        &self.drive
    }

    /// 博客服务。
    pub fn blog_service(&self) -> &BlogService {
        &self.blog
    }

    /// 博客服务的 `Arc` 句柄。
    ///
    /// **给需要 `tokio::spawn` 的场景用** —— 后台任务要持有 service 的所有权，
    /// 而 `AppState` 是按值克隆的。
    pub fn blog_service_arc(&self) -> std::sync::Arc<BlogService> {
        std::sync::Arc::new(self.blog.clone())
    }
}

/// 同步探测 FTS5 是否可用。
///
/// **用独立线程查** —— 不能在运行时里直接 `block_on`（会死锁），
/// 也不能用 `block_in_place`（`current_thread` 运行时里会 panic）。
///
/// 探测失败一律当作"不可用" —— 降级到 LIKE 模式照样能搜。
fn probe_fts5_blocking(pool: &SqlitePool) -> bool {
    let pool = pool.clone();
    std::thread::spawn(move || {
        // 独立线程里建一个自己的运行时查 —— 不借用调用方的运行时上下文。
        let rt = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(e) => {
                tracing::warn!(error = %e, "构建探测运行时失败，博客搜索将降级到 LIKE 模式");
                return false;
            }
        };

        rt.block_on(crate::services::blog::fts::probe_fts5(&pool))
    })
    .join()
    .unwrap_or(false)
}
