//! 首次初始化服务。
//!
//! **核心约束：初始化只能做一次。**
//!
//! 判据是"数据库里是否已存在管理员账号"这个客观事实，
//! 不是一个可翻转的开关位。已初始化时直接拒绝，不修改任何数据。
//!
//! 并发安全靠数据库唯一约束兜底：两个并发请求都通过了"查空"检查时，
//! 后到的那个会撞唯一约束，被映射成 `70003` 或 `70001`。

use chrono::Utc;
use sqlx::{Row, SqlitePool};

use crate::config::BootstrapAdmin;
use crate::error::{AppError, ErrorCode};
use crate::models::{AdminUser, SetupStatus};
use crate::repositories::sqlx_impl::SqlxAdminRepository;
use crate::repositories::AdminRepository;
use crate::services::crypto;
use crate::services::validation;

/// 初始化结果。
#[derive(Debug, Clone)]
pub struct SetupResult {
    pub admin: AdminUser,
    /// 会话 token 明文，仅此一次返回。
    pub token: String,
    pub expires_at: chrono::DateTime<Utc>,
}

/// 初始化相关业务。
#[derive(Clone)]
pub struct SetupService {
    pool: SqlitePool,
}

impl SetupService {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// 查询站点是否已初始化。
    pub async fn status(&self) -> Result<SetupStatus, AppError> {
        let repo = SqlxAdminRepository::new(self.pool.clone());
        let initialized = repo.exists_any_admin().await?;

        // 已初始化时取用户名给登录页预填；未初始化时是 null。
        let admin_username = if initialized {
            self.find_single_admin_username().await?
        } else {
            None
        };

        Ok(SetupStatus {
            initialized,
            web_setup_available: !initialized,
            admin_username,
        })
    }

    /// 取出唯一管理员的用户名。
    async fn find_single_admin_username(&self) -> Result<Option<String>, AppError> {
        let row = sqlx::query("SELECT username FROM admin_account LIMIT 1")
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(|r| r.get::<String, _>("username")))
    }

    /// 创建第一个管理员。
    ///
    /// 已初始化时直接拒绝，**不进入任何写路径**。
    pub async fn create_admin(
        &self,
        username: &str,
        password: &str,
        password_confirmation: &str,
        session_ttl_secs: i64,
    ) -> Result<SetupResult, AppError> {
        // 1. 先查是否已初始化。有就直接拒绝，一行数据都不改。
        let repo = SqlxAdminRepository::new(self.pool.clone());
        if repo.exists_any_admin().await? {
            return Err(AppError::business(ErrorCode::AlreadyInitialized));
        }

        // 2. 参数校验。
        validation::validate_username(username)?;
        validation::validate_password(password)?;
        validation::validate_password_confirmation(password, password_confirmation)?;

        // 3. 哈希并落库。唯一约束兜住并发。
        let hash = crypto::hash_password(password)?;
        let created = repo.create_admin(username, &hash).await?;

        let admin = match created {
            Some(a) => a,
            None => {
                // 并发下另一个请求先建成了。查一下现在的真实状态：
                // 有账号就是"已初始化"，没有就是用户名撞了。
                if repo.exists_any_admin().await? {
                    return Err(AppError::business(ErrorCode::AlreadyInitialized));
                }
                return Err(AppError::business(ErrorCode::UsernameTaken));
            }
        };

        // 4. 建会话，直接返回 token 让前端自动登录（任务 I-09）。
        let token = crypto::generate_token();
        let token_hash = crypto::token_digest(&token);
        let expires_at = Utc::now() + chrono::Duration::seconds(session_ttl_secs);

        sqlx::query(
            "INSERT INTO admin_session \
             (admin_id, token_hash, expires_at, created_at, last_used_at) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(admin.id)
        .bind(&token_hash)
        .bind(crate::db::time::format_timestamp(expires_at))
        .bind(crate::db::time::format_timestamp(Utc::now()))
        .bind(crate::db::time::format_timestamp(Utc::now()))
        .execute(&self.pool)
        .await?;

        Ok(SetupResult {
            admin,
            token,
            expires_at,
        })
    }
}

/// 环境变量建号。
///
/// 已有账号时跳过，不覆盖密码 —— 避免重启把线上改过的密码冲掉。
pub async fn ensure_bootstrap_admin(
    pool: &sqlx::SqlitePool,
    bootstrap: &BootstrapAdmin,
) -> Result<(), AppError> {
    let repo = SqlxAdminRepository::new(pool.clone());

    if repo.exists_any_admin().await? {
        tracing::info!("已存在管理员账号，跳过环境变量建号");
        return Ok(());
    }

    validation::validate_username(&bootstrap.username)?;
    validation::validate_password(&bootstrap.password)?;

    let hash = crypto::hash_password(&bootstrap.password)?;
    match repo.create_admin(&bootstrap.username, &hash).await? {
        Some(admin) => {
            tracing::info!(username = %admin.username, "已通过环境变量创建管理员账号");
            Ok(())
        }
        None => {
            // 并发：另一个实例先建成了。跳过即可，不算失败。
            tracing::info!("并发场景下账号已被创建，跳过环境变量建号");
            Ok(())
        }
    }
}
