//! 应用状态。
//!
//! 装着连接池、配置与各个 service。service 层在这里构造并共享。

use sqlx::SqlitePool;

use crate::config::Config;
use crate::services::{
    auth::AuthService, config_service::SiteConfigService, drive::DriveService, setup::SetupService,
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
}

impl AppState {
    /// 用连接池与配置构造状态。
    pub fn new(pool: SqlitePool, config: Config) -> Self {
        let setup = SetupService::new(pool.clone());
        let auth = AuthService::new(pool.clone(), config.clone());
        let drive = DriveService::new(
            pool.clone(),
            config.storage_dir.clone(),
            config.drive_upload_max_size,
        );
        // 站点配置要解析 Logo 的网盘节点引用 —— 依赖 drive 服务。
        let site_config = SiteConfigService::new(pool.clone(), drive.clone());

        Self {
            pool,
            config,
            setup,
            auth,
            site_config,
            drive,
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
}
