//! 认证与会话服务。
//!
//! 权限校验在这一层：会话是否有效、账号是否被锁定，都由这里判定。
//!
//! 安全要点：
//! - 用户名不存在与密码错误返回**同一个错误码与文案**，防止账号枚举。
//! - 用户名不存在时也走一遍 Argon2id 验证，避免响应时间差异泄露账号存在性。
//! - 会话 token 存摘要不存明文。
//! - 登出删除会话行，旧 token 立即失效。

use chrono::{DateTime, Duration, Utc};
use sqlx::SqlitePool;

use crate::config::Config;
use crate::error::{AppError, ErrorCode};
use crate::models::{AdminUser, Session};
use crate::repositories::sqlx::{SqlxAdminRepository, SqlxSessionRepository};
use crate::repositories::{AdminRepository, SessionRepository};
use crate::services::crypto;

/// 登录成功的结果。
#[derive(Debug, Clone)]
pub struct LoginResult {
    pub token: String,
    pub expires_at: DateTime<Utc>,
    pub admin: AdminUser,
}

/// 登录失败时的锁定信息。
#[derive(Debug, Clone)]
pub struct LockoutInfo {
    /// 剩余锁定秒数。
    pub remaining_secs: i64,
}

/// 认证相关业务。
#[derive(Clone)]
pub struct AuthService {
    pool: SqlitePool,
    config: Config,
}

impl AuthService {
    pub fn new(pool: SqlitePool, config: Config) -> Self {
        Self { pool, config }
    }

    /// 管理员登录。
    ///
    /// 站点未初始化时返回 `70002` —— 没有账号就无从登录。
    pub async fn login(
        &self,
        username: &str,
        password: &str,
        ip_address: &str,
        user_agent: Option<&str>,
    ) -> Result<LoginResult, AppError> {
        let admin_repo = SqlxAdminRepository::new(self.pool.clone());

        // 没账号就没法登录。
        if !admin_repo.exists_any_admin().await? {
            return Err(AppError::business(ErrorCode::NotInitialized));
        }

        // 先查锁定状态。被锁了直接拒绝，不再验证密码。
        self.check_lockout(username, ip_address).await?;

        let stored = admin_repo.find_by_username(username).await?;

        let (hash_to_verify, admin) = match &stored {
            Some(a) => (a.password_hash.clone(), Some(a.clone())),
            None => (crypto::dummy_hash().to_string(), None),
        };

        // 无论账号存不存在都跑一遍 Argon2id，抹平响应时间差异。
        let password_ok = crypto::verify_password(password, &hash_to_verify);

        let Some(admin) = admin else {
            // 账号不存在：记一次失败，返回与"密码错"完全相同的错误。
            admin_repo
                .record_login_failure(username, ip_address, false)
                .await?;
            return Err(AppError::business(ErrorCode::InvalidCredentials));
        };

        if !password_ok {
            admin_repo
                .record_login_failure(username, ip_address, false)
                .await?;
            return Err(AppError::business(ErrorCode::InvalidCredentials));
        }

        // 登录成功：清掉该用户名的失败记录。
        admin_repo.clear_login_attempts(username).await?;
        admin_repo
            .record_login_failure(username, ip_address, true)
            .await?;

        self.create_session(&admin, ip_address, user_agent).await
    }

    /// 建会话并返回明文 token。
    async fn create_session(
        &self,
        admin: &AdminUser,
        ip_address: &str,
        user_agent: Option<&str>,
    ) -> Result<LoginResult, AppError> {
        let token = crypto::generate_token();
        let token_hash = crypto::token_digest(&token);
        let expires_at = Utc::now() + Duration::seconds(self.config.session_ttl_secs);

        sqlx::query(
            "INSERT INTO admin_session \
             (admin_id, token_hash, user_agent, ip_address, expires_at, created_at, last_used_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(admin.id)
        .bind(&token_hash)
        .bind(user_agent)
        .bind(ip_address)
        .bind(crate::db::time::format_timestamp(expires_at))
        .bind(crate::db::time::format_timestamp(Utc::now()))
        .bind(crate::db::time::format_timestamp(Utc::now()))
        .execute(&self.pool)
        .await?;

        Ok(LoginResult {
            token,
            expires_at,
            admin: admin.clone(),
        })
    }

    /// 校验 token，返回对应管理员。
    ///
    /// 令牌不存在 → `20005`；会话过期 → `20002`。
    ///
    /// 两种情况对外都是 401 —— 区别只在错误码，不泄露额外信息。
    pub async fn authenticate(&self, token: &str) -> Result<AdminUser, AppError> {
        let session = self.lookup_session(&crypto::token_digest(token)).await?;

        let admin_repo = SqlxAdminRepository::new(self.pool.clone());
        let admin = admin_repo
            .find_by_id(session.admin_id)
            .await?
            .ok_or_else(|| AppError::business(ErrorCode::TokenInvalid))?;

        Ok(admin)
    }

    /// 查会话并判定是否过期。
    ///
    /// 拆成两步的原因：契约把"会话过期"（`20002`）与"凭证无效"（`20005`）
    /// 分成两个错误码，但 SQL 里带 `expires_at > ?` 过滤后两者都是 `None`，
    /// 死码 `20002` 从没被用上。先按摘要查（不过滤），再由这里判过期。
    async fn lookup_session(&self, token_hash: &str) -> Result<Session, AppError> {
        let session_repo = SqlxSessionRepository::new(self.pool.clone());

        let session = session_repo
            .find_session_by_hash(token_hash)
            .await?
            .ok_or_else(|| AppError::business(ErrorCode::TokenInvalid))?;

        if session.expires_at <= Utc::now() {
            return Err(AppError::business(ErrorCode::SessionExpired));
        }

        Ok(session)
    }

    /// 登出：删除会话行，旧 token 立即失效。
    pub async fn logout(&self, token_hash: &str) -> Result<(), AppError> {
        let session_repo = SqlxSessionRepository::new(self.pool.clone());
        session_repo.delete_session(token_hash).await
    }

    /// 取当前会话信息（给 `/api/auth/me` 用）。
    pub async fn current_session(&self, token_hash: &str) -> Result<Session, AppError> {
        self.lookup_session(token_hash).await
    }

    /// 取会话对应的账号创建时间（给 `/api/auth/me` 用）。
    pub async fn authenticate_session_admin(
        &self,
        token_hash: &str,
    ) -> Result<chrono::DateTime<chrono::Utc>, AppError> {
        let session = self.current_session(token_hash).await?;
        let admin_repo = SqlxAdminRepository::new(self.pool.clone());
        admin_repo
            .find_by_id(session.admin_id)
            .await?
            .map(|a| a.created_at)
            .ok_or_else(|| AppError::business(ErrorCode::TokenInvalid))
    }

    /// 检查账号或 IP 是否被锁定。
    ///
    /// 账号维度与 IP 维度任一命中即拒绝。
    async fn check_lockout(&self, username: &str, ip_address: &str) -> Result<(), AppError> {
        let admin_repo = SqlxAdminRepository::new(self.pool.clone());
        let window_start = Utc::now() - Duration::seconds(self.config.login_window_secs);

        let username_failures = admin_repo
            .count_failed_attempts(username, window_start)
            .await?;
        let ip_failures = admin_repo
            .count_failed_attempts_by_ip(ip_address, window_start)
            .await?;

        let locked = username_failures >= self.config.login_max_attempts as i64
            || ip_failures >= (self.config.login_max_attempts as i64 * 4);

        if locked {
            let remaining = self.config.login_lockout_secs;
            let minutes = (remaining / 60).max(1);
            return Err(AppError::business_with(
                ErrorCode::AccountLocked,
                format!("登录失败次数过多，账号已被临时锁定，请 {minutes} 分钟后再试"),
            ));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lockout_message_mentifies_minutes() {
        let err = AppError::business_with(
            ErrorCode::AccountLocked,
            "登录失败次数过多，账号已被临时锁定，请 12 分钟后再试",
        );
        assert_eq!(err.code(), ErrorCode::AccountLocked);
        assert!(err.to_string().contains("12 分钟"));
    }

    #[test]
    fn lockout_code_is_429_not_401() {
        // 前端靠状态码区分"跳登录页"和"留在登录页看倒计时"
        assert_eq!(
            ErrorCode::AccountLocked.status(),
            axum::http::StatusCode::TOO_MANY_REQUESTS
        );
    }
}
