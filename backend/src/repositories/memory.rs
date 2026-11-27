//! 内存仓储实现。
//!
//! 数据库产品待定，本地不一定有可用的数据库服务。内存实现让集成测试能在
//! 没有外部依赖的环境里跑通，验证接口层与业务层的真实行为。
//!
//! 语义刻意与 SQL 实现对齐：
//! - `create_admin` 在用户名重复时返回 `None`（对应数据库唯一约束）。
//! - `publish_draft` 插入新版本，旧版本保留。
//! - `find_valid_session` 对过期会话返回 `None`。

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};

use crate::error::AppResult;
use crate::models::{
    AdminId, AdminUser, ConfigStatus, Session, SessionId, SiteConfig, SiteConfigContent,
};
use crate::repositories::{AdminRepository, SessionRepository, SiteConfigRepository};

/// 内存实现共用的状态。
#[derive(Default)]
struct MemoryState {
    admins: Vec<AdminUser>,
    sessions: Vec<Session>,
    /// (username, ip, succeeded, created_at)
    login_attempts: Vec<(String, String, bool, DateTime<Utc>)>,
    drafts: Vec<SiteConfig>,
    published: Vec<SiteConfig>,
}

/// 内存版管理员仓储。
pub struct InMemoryAdminRepository {
    state: Mutex<MemoryState>,
    next_id: AtomicI64,
}

impl Default for InMemoryAdminRepository {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryAdminRepository {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(MemoryState::default()),
            next_id: AtomicI64::new(1),
        }
    }
}

#[async_trait]
impl AdminRepository for InMemoryAdminRepository {
    async fn find_by_username(&self, username: &str) -> AppResult<Option<AdminUser>> {
        let state = self.state.lock().expect("内存仓储锁不会中毒");
        Ok(state
            .admins
            .iter()
            .find(|a| a.username == username)
            .cloned())
    }

    async fn find_by_id(&self, id: AdminId) -> AppResult<Option<AdminUser>> {
        let state = self.state.lock().expect("内存仓储锁不会中毒");
        Ok(state.admins.iter().find(|a| a.id == id).cloned())
    }

    async fn exists_any_admin(&self) -> AppResult<bool> {
        let state = self.state.lock().expect("内存仓储锁不会中毒");
        Ok(!state.admins.is_empty())
    }

    async fn create_admin(&self, username: &str, password_hash: &str) -> AppResult<Option<AdminUser>> {
        let mut state = self.state.lock().expect("内存仓储锁不会中毒");

        // 模拟数据库唯一约束：用户名重复直接失败。
        if state.admins.iter().any(|a| a.username == username) {
            return Ok(None);
        }

        let admin = AdminUser {
            id: self.next_id.fetch_add(1, Ordering::SeqCst),
            username: username.to_string(),
            password_hash: password_hash.to_string(),
            created_at: Utc::now(),
        };
        state.admins.push(admin.clone());
        Ok(Some(admin))
    }

    async fn count_failed_attempts(&self, username: &str, since: DateTime<Utc>) -> AppResult<i64> {
        let state = self.state.lock().expect("内存仓储锁不会中毒");
        Ok(state
            .login_attempts
            .iter()
            .filter(|(u, _, ok, at)| u == username && !ok && *at >= since)
            .count() as i64)
    }

    async fn count_failed_attempts_by_ip(
        &self,
        ip: &str,
        since: DateTime<Utc>,
    ) -> AppResult<i64> {
        let state = self.state.lock().expect("内存仓储锁不会中毒");
        Ok(state
            .login_attempts
            .iter()
            .filter(|(_, addr, ok, at)| addr == ip && !ok && *at >= since)
            .count() as i64)
    }

    async fn record_login_failure(
        &self,
        username: &str,
        ip: &str,
        succeeded: bool,
    ) -> AppResult<()> {
        let mut state = self.state.lock().expect("内存仓储锁不会中毒");
        state.login_attempts.push((
            username.to_string(),
            ip.to_string(),
            succeeded,
            Utc::now(),
        ));
        Ok(())
    }

    async fn clear_login_attempts(&self, username: &str) -> AppResult<()> {
        let mut state = self.state.lock().expect("内存仓储锁不会中毒");
        state.login_attempts.retain(|(u, _, _, _)| u != username);
        Ok(())
    }
}

/// 内存版会话仓储。
pub struct InMemorySessionRepository {
    state: Mutex<MemoryState>,
    next_id: AtomicI64,
}

impl Default for InMemorySessionRepository {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemorySessionRepository {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(MemoryState::default()),
            next_id: AtomicI64::new(1),
        }
    }
}

#[async_trait]
impl SessionRepository for InMemorySessionRepository {
    async fn create_session(
        &self,
        admin_id: AdminId,
        token_hash: &str,
        user_agent: Option<&str>,
        ip_address: Option<&str>,
        expires_at: DateTime<Utc>,
    ) -> AppResult<Session> {
        let mut state = self.state.lock().expect("内存仓储锁不会中毒");

        if state.sessions.iter().any(|s| s.token_hash == token_hash) {
            return Ok(state
                .sessions
                .iter()
                .find(|s| s.token_hash == token_hash)
                .cloned()
                .expect("刚检查过存在"));
        }

        let now = Utc::now();
        let session = Session {
            id: self.next_id.fetch_add(1, Ordering::SeqCst),
            admin_id,
            token_hash: token_hash.to_string(),
            user_agent: user_agent.map(str::to_string),
            ip_address: ip_address.map(str::to_string),
            expires_at,
            created_at: now,
            last_used_at: now,
        };
        state.sessions.push(session.clone());
        Ok(session)
    }

    async fn find_valid_session(&self, token_hash: &str) -> AppResult<Option<Session>> {
        let state = self.state.lock().expect("内存仓储锁不会中毒");
        let now = Utc::now();
        Ok(state
            .sessions
            .iter()
            .find(|s| s.token_hash == token_hash && s.expires_at > now)
            .cloned())
    }

    async fn find_session_by_hash(&self, token_hash: &str) -> AppResult<Option<Session>> {
        let state = self.state.lock().expect("内存仓储锁不会中毒");
        Ok(state
            .sessions
            .iter()
            .find(|s| s.token_hash == token_hash)
            .cloned())
    }

    async fn delete_session(&self, token_hash: &str) -> AppResult<()> {
        let mut state = self.state.lock().expect("内存仓储锁不会中毒");
        state.sessions.retain(|s| s.token_hash != token_hash);
        Ok(())
    }

    async fn purge_expired_sessions(&self) -> AppResult<u64> {
        let mut state = self.state.lock().expect("内存仓储锁不会中毒");
        let now = Utc::now();
        let before = state.sessions.len();
        state.sessions.retain(|s| s.expires_at > now);
        Ok((before - state.sessions.len()) as u64)
    }

    async fn touch_session(&self, id: SessionId) -> AppResult<()> {
        let mut state = self.state.lock().expect("内存仓储锁不会中毒");
        if let Some(s) = state.sessions.iter_mut().find(|s| s.id == id) {
            s.last_used_at = Utc::now();
        }
        Ok(())
    }
}

/// 内存版站点配置仓储。
pub struct InMemorySiteConfigRepository {
    state: Mutex<MemoryState>,
    next_id: AtomicI64,
}

impl Default for InMemorySiteConfigRepository {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemorySiteConfigRepository {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(MemoryState::default()),
            next_id: AtomicI64::new(1),
        }
    }
}

#[async_trait]
impl SiteConfigRepository for InMemorySiteConfigRepository {
    async fn get_draft(&self) -> AppResult<Option<SiteConfig>> {
        let state = self.state.lock().expect("内存仓储锁不会中毒");
        Ok(state.drafts.first().cloned())
    }

    async fn get_published(&self) -> AppResult<Option<SiteConfig>> {
        let state = self.state.lock().expect("内存仓储锁不会中毒");
        Ok(state
            .published
            .iter()
            .filter(|c| c.status == ConfigStatus::Published)
            .max_by_key(|c| c.version)
            .cloned())
    }

    async fn save_draft(&self, content: &SiteConfigContent) -> AppResult<SiteConfig> {
        let mut state = self.state.lock().expect("内存仓储锁不会中毒");
        let now = Utc::now();

        let next_version = state
            .drafts
            .iter()
            .chain(state.published.iter())
            .map(|c| c.version)
            .max()
            .unwrap_or(0)
            + 1;

        if let Some(draft) = state.drafts.first_mut() {
            draft.content = content.clone();
            draft.updated_at = now;
            return Ok(draft.clone());
        }

        let draft = SiteConfig {
            id: self.next_id.fetch_add(1, Ordering::SeqCst),
            status: ConfigStatus::Draft,
            version: next_version,
            content: content.clone(),
            published_at: None,
            created_at: now,
            updated_at: now,
        };
        state.drafts.push(draft.clone());
        Ok(draft)
    }

    async fn publish_draft(&self) -> AppResult<SiteConfig> {
        let mut state = self.state.lock().expect("内存仓储锁不会中毒");
        let now = Utc::now();

        let content = state
            .drafts
            .first()
            .map(|d| d.content.clone())
            .ok_or_else(|| {
                crate::error::AppError::business(crate::error::ErrorCode::ValidationFailed)
            })?;

        let next_version = state
            .drafts
            .iter()
            .chain(state.published.iter())
            .map(|c| c.version)
            .max()
            .unwrap_or(0)
            + 1;

        let published = SiteConfig {
            id: self.next_id.fetch_add(1, Ordering::SeqCst),
            status: ConfigStatus::Published,
            version: next_version,
            content,
            published_at: Some(now),
            created_at: now,
            updated_at: now,
        };
        state.published.push(published.clone());
        Ok(published)
    }

    async fn delete_draft(&self) -> AppResult<bool> {
        let mut state = self.state.lock().expect("内存仓储锁不会中毒");
        let before = state.drafts.len();
        state.drafts.clear();
        Ok(before > 0)
    }
}

/// 三个内存仓储共享同一份状态，方便测试里组合使用。
pub struct MemoryRepositories {
    pub admins: InMemoryAdminRepository,
    pub sessions: InMemorySessionRepository,
    pub configs: InMemorySiteConfigRepository,
}

impl Default for MemoryRepositories {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryRepositories {
    pub fn new() -> Self {
        Self {
            admins: InMemoryAdminRepository::new(),
            sessions: InMemorySessionRepository::new(),
            configs: InMemorySiteConfigRepository::new(),
        }
    }
}
