//! 数据访问层。
//!
//! 这一层只管读写，不含业务判断。业务规则（谁能看到什么、能不能建第二个账号）
//! 一律在 service 层做。
//!
//! 之所以定义 trait：数据库产品待定，集成测试需要在没有数据库服务的环境下
//! 跑起来；挂一个内存实现即可，接口层和业务层的代码完全不用改。

pub mod memory;
pub mod sqlx;

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::error::AppResult;
use crate::models::{
    AdminId, AdminUser, ConfigId, Session, SessionId, SiteConfig, SiteConfigContent,
};

/// 管理员账号仓储。
#[async_trait]
pub trait AdminRepository: Send + Sync {
    /// 按用户名查账号。
    async fn find_by_username(&self, username: &str) -> AppResult<Option<AdminUser>>;

    /// 按 ID 查账号。
    async fn find_by_id(&self, id: AdminId) -> AppResult<Option<AdminUser>>;

    /// 查询是否已存在管理员账号。**初始化状态的唯一判据**。
    async fn exists_any_admin(&self) -> AppResult<bool>;

    /// 创建管理员。
    ///
    /// 返回 `None` 表示用户名冲突（由数据库唯一约束兜底，并发下也可靠）。
    async fn create_admin(
        &self,
        username: &str,
        password_hash: &str,
    ) -> AppResult<Option<AdminUser>>;

    /// 统计某用户名在 `since` 之后的失败次数。
    async fn count_failed_attempts(&self, username: &str, since: DateTime<Utc>) -> AppResult<i64>;

    /// 统计某 IP 在 `since` 之后的失败次数。
    async fn count_failed_attempts_by_ip(&self, ip: &str, since: DateTime<Utc>) -> AppResult<i64>;

    /// 记录一次登录失败。
    async fn record_login_failure(
        &self,
        username: &str,
        ip: &str,
        succeeded: bool,
    ) -> AppResult<()>;

    /// 删除某用户名的全部登录记录。登录成功时调用。
    async fn clear_login_attempts(&self, username: &str) -> AppResult<()>;
}

/// 会话仓储。
#[async_trait]
pub trait SessionRepository: Send + Sync {
    /// 创建会话，存 token 摘要。
    async fn create_session(
        &self,
        admin_id: AdminId,
        token_hash: &str,
        user_agent: Option<&str>,
        ip_address: Option<&str>,
        expires_at: DateTime<Utc>,
    ) -> AppResult<Session>;

    /// 按摘要查会话。会话不存在或已过期都返回 `None`。
    async fn find_valid_session(&self, token_hash: &str) -> AppResult<Option<Session>>;

    /// 按摘要查会话，**不过滤过期**。
    ///
    /// 为什么要区分于 `find_valid_session`：契约把"会话过期"（`20002`）
    /// 与"凭证无效"（`20005`）分成两个错误码，但 SQL 里带
    /// `expires_at > ?` 过滤后两者都变成 `None`，死码无法区分。
    ///
    /// 拆成"先按摘要查、再由调用方判断过期"之后：
    /// - 过期 → `20002`
    /// - 查不到 → `20005`
    ///
    /// 两种情况对外都是 401，区别只在错误码 —— 不泄露任何额外信息。
    async fn find_session_by_hash(&self, token_hash: &str) -> AppResult<Option<Session>>;

    /// 按摘要删除会话。登出时调用，删掉即立即失效。
    async fn delete_session(&self, token_hash: &str) -> AppResult<()>;

    /// 清理过期会话。启动时调用。
    async fn purge_expired_sessions(&self) -> AppResult<u64>;

    /// 更新会话的最近使用时间。
    ///
    /// 为避免每次请求都写库，由调用方按时间间隔决定是否真的调用。
    async fn touch_session(&self, id: SessionId) -> AppResult<()>;
}

/// 站点配置仓储。
#[async_trait]
pub trait SiteConfigRepository: Send + Sync {
    /// 读取草稿版本（`status='draft'`，固定最多一行）。
    async fn get_draft(&self) -> AppResult<Option<SiteConfig>>;

    /// 读取当前生效的已发布版本（`version` 最大的 published）。
    async fn get_published(&self) -> AppResult<Option<SiteConfig>>;

    /// 保存草稿。草稿不存在则创建（`version = MAX(version)+1`），存在则原地更新。
    async fn save_draft(&self, content: &SiteConfigContent) -> AppResult<SiteConfig>;

    /// 发布草稿：插入一条新的 `published` 行，旧版本保留为历史。
    async fn publish_draft(&self) -> AppResult<SiteConfig>;

    /// 删除草稿行。放弃草稿时调用。
    async fn delete_draft(&self) -> AppResult<bool>;
}

/// 站点配置仓储需要 ID，回显用。
pub type SiteConfigId = ConfigId;

#[cfg(test)]
mod tests {
    use super::*;

    /// trait 必须能被 dyn 使用：service 层要同时接受真实实现与内存实现。
    fn assert_object_safe() {
        fn _uses(_repo: &dyn AdminRepository) {}
        fn _uses_session(_repo: &dyn SessionRepository) {}
        fn _uses_config(_repo: &dyn SiteConfigRepository) {}
    }

    #[test]
    fn repository_traits_are_object_safe() {
        assert_object_safe();
    }
}
