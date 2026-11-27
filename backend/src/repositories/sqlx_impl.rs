//! SQLx 数据访问实现。
//!
//! **只用 SQLite**（契约 §六 B-01）。SQLite 有两处与通用 SQL 不同，
//! 这里统一收口：
//!
//! - **时间**：没有原生时间类型，用 TEXT 存 ISO 8601 UTC 字符串
//!   （`db::time`），字典序即时间序。
//! - **布尔**：没有原生布尔类型，用 INTEGER 0/1 存。
//!   读出来**必须转成 `bool`**，不能让 `1`/`0` 漏到 JSON 响应里。
//!
//! 查询全部参数化，不拼接 SQL 字符串。

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::sqlite::SqliteRow;
use sqlx::Row;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::models::{
    AdminId, AdminUser, ConfigStatus, Session, SessionId, SiteConfig, SiteConfigContent,
};
use crate::repositories::{AdminRepository, SessionRepository, SiteConfigRepository};

/// 从任意一行取字符串字段。
fn row_string(row: &SqliteRow, col: &str) -> AppResult<String> {
    row.try_get::<String, _>(col)
        .map_err(|e| AppError::Internal(format!("读取列 {col} 失败：{e}")))
}

/// 从任意一行取可选字符串字段。
fn row_opt_string(row: &SqliteRow, col: &str) -> AppResult<Option<String>> {
    row.try_get::<Option<String>, _>(col)
        .map_err(|e| AppError::Internal(format!("读取列 {col} 失败：{e}")))
}

/// 从任意一行取整数字段。
fn row_i64(row: &SqliteRow, col: &str) -> AppResult<i64> {
    row.try_get::<i64, _>(col)
        .map_err(|e| AppError::Internal(format!("读取列 {col} 失败：{e}")))
}

/// 从任意一行取可选整数字段。
fn row_opt_i64(row: &SqliteRow, col: &str) -> AppResult<Option<i64>> {
    row.try_get::<Option<i64>, _>(col)
        .map_err(|e| AppError::Internal(format!("读取列 {col} 失败：{e}")))
}

/// 从任意一行取布尔字段。
///
/// SQLite 没有原生布尔类型，列里存的是 INTEGER 0/1。
/// 驱动支持直接解出 `bool`，但为了兼容"列被手工写成了别的整数值"的情况，
/// 这里按整数读、再自己转 —— 读出来的永远是 `true`/`false`，不会是 `1`/`0`。
fn row_opt_bool(row: &SqliteRow, col: &str) -> AppResult<Option<bool>> {
    if let Some(v) = row_opt_i64(row, col)? {
        return Ok(Some(v != 0));
    }

    // 兜底：某些驱动能直接解出 bool。
    row.try_get::<Option<bool>, _>(col)
        .map_err(|e| AppError::Internal(format!("读取列 {col} 失败：{e}")))
}

/// 从任意一行取时间字段。
///
/// 时间列以 RFC 3339 字符串存储（见 `db::time`），这里解析回强类型。
fn row_timestamp(row: &SqliteRow, col: &str) -> AppResult<DateTime<Utc>> {
    let raw = row_string(row, col)?;
    crate::db::time::parse_timestamp(&raw)
}

/// 从任意一行取可选时间字段。
fn row_opt_timestamp(row: &SqliteRow, col: &str) -> AppResult<Option<DateTime<Utc>>> {
    match row_opt_string(row, col)? {
        Some(raw) => Ok(Some(crate::db::time::parse_timestamp(&raw)?)),
        None => Ok(None),
    }
}

/// 判断 SQL 错误是否是唯一约束冲突。
///
/// SQLite 的唯一约束冲突错误码是 `SQLITE_CONSTRAINT_UNIQUE`（2067），
/// 错误信息里含 "UNIQUE constraint failed"。
/// 唯一约束是并发初始化唯一可靠的防线，所以这个判断必须准。
fn is_unique_violation(err: &sqlx::Error) -> bool {
    match err {
        sqlx::Error::Database(db_err) => {
            let msg = db_err.message().to_lowercase();
            msg.contains("unique") || msg.contains("duplicate")
        }
        _ => false,
    }
}

/// SQLx 版管理员仓储。
pub struct SqlxAdminRepository {
    pool: sqlx::SqlitePool,
}

impl SqlxAdminRepository {
    pub fn new(pool: sqlx::SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl AdminRepository for SqlxAdminRepository {
    async fn find_by_username(&self, username: &str) -> AppResult<Option<AdminUser>> {
        let row = sqlx::query(
            "SELECT id, username, password_hash, created_at FROM admin_account WHERE username = ?",
        )
        .bind(username)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => Ok(Some(AdminUser {
                id: row_i64(&r, "id")?,
                username: row_string(&r, "username")?,
                password_hash: row_string(&r, "password_hash")?,
                created_at: row_timestamp(&r, "created_at")?,
            })),
            None => Ok(None),
        }
    }

    async fn find_by_id(&self, id: AdminId) -> AppResult<Option<AdminUser>> {
        let row = sqlx::query(
            "SELECT id, username, password_hash, created_at FROM admin_account WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => Ok(Some(AdminUser {
                id: row_i64(&r, "id")?,
                username: row_string(&r, "username")?,
                password_hash: row_string(&r, "password_hash")?,
                created_at: row_timestamp(&r, "created_at")?,
            })),
            None => Ok(None),
        }
    }

    async fn exists_any_admin(&self) -> AppResult<bool> {
        // 初始化状态的唯一判据：表里有没有行。
        let row = sqlx::query("SELECT COUNT(*) AS cnt FROM admin_account")
            .fetch_one(&self.pool)
            .await?;
        Ok(row_i64(&row, "cnt")? > 0)
    }

    async fn create_admin(&self, username: &str, password_hash: &str) -> AppResult<Option<AdminUser>> {
        let now = crate::db::time::format_timestamp(Utc::now());

        // 用 RETURNING 拿自增 ID：SQLite 3.35+ 支持 RETURNING。
        // 各产品对 `last_insert_id()` 的返回行为不一致，
        // RETURNING 是更稳的写法。
        let result = sqlx::query(
            "INSERT INTO admin_account (username, password_hash, created_at, updated_at) \
             VALUES (?, ?, ?, ?) RETURNING id",
        )
        .bind(username)
        .bind(password_hash)
        .bind(&now)
        .bind(&now)
        .fetch_optional(&self.pool)
        .await;

        let row = match result {
            Ok(Some(r)) => r,
            Ok(None) => return Ok(None),
            // 用户名冲突：唯一约束拦下了，语义上等价于"已存在"。
            Err(e) if is_unique_violation(&e) => return Ok(None),
            Err(e) => return Err(e.into()),
        };

        let id = row_i64(&row, "id")?;

        Ok(Some(AdminUser {
            id,
            username: username.to_string(),
            password_hash: password_hash.to_string(),
            created_at: Utc::now(),
        }))
    }

    async fn count_failed_attempts(&self, username: &str, since: DateTime<Utc>) -> AppResult<i64> {
        let row = sqlx::query(
            "SELECT COUNT(*) AS cnt FROM login_attempt \
             WHERE username = ? AND succeeded = FALSE AND created_at >= ?",
        )
        .bind(username)
        .bind(crate::db::time::format_timestamp(since))
        .fetch_one(&self.pool)
        .await?;
        Ok(row_i64(&row, "cnt")?)
    }

    async fn count_failed_attempts_by_ip(
        &self,
        ip: &str,
        since: DateTime<Utc>,
    ) -> AppResult<i64> {
        let row = sqlx::query(
            "SELECT COUNT(*) AS cnt FROM login_attempt \
             WHERE ip_address = ? AND succeeded = FALSE AND created_at >= ?",
        )
        .bind(ip)
        .bind(crate::db::time::format_timestamp(since))
        .fetch_one(&self.pool)
        .await?;
        Ok(row_i64(&row, "cnt")?)
    }

    async fn record_login_failure(
        &self,
        username: &str,
        ip: &str,
        succeeded: bool,
    ) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO login_attempt (username, ip_address, succeeded, created_at) \
             VALUES (?, ?, ?, ?)",
        )
        .bind(username)
        .bind(ip)
        .bind(succeeded)
        .bind(crate::db::time::format_timestamp(Utc::now()))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn clear_login_attempts(&self, username: &str) -> AppResult<()> {
        sqlx::query("DELETE FROM login_attempt WHERE username = ?")
            .bind(username)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

/// SQLx 版会话仓储。
pub struct SqlxSessionRepository {
    pool: sqlx::SqlitePool,
}

impl SqlxSessionRepository {
    pub fn new(pool: sqlx::SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl SessionRepository for SqlxSessionRepository {
    async fn create_session(
        &self,
        admin_id: AdminId,
        token_hash: &str,
        user_agent: Option<&str>,
        ip_address: Option<&str>,
        expires_at: DateTime<Utc>,
    ) -> AppResult<Session> {
        let now = Utc::now();
        sqlx::query(
            "INSERT INTO admin_session \
             (admin_id, token_hash, user_agent, ip_address, expires_at, created_at, last_used_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(admin_id)
        .bind(token_hash)
        .bind(user_agent)
        .bind(ip_address)
        .bind(crate::db::time::format_timestamp(expires_at))
        .bind(crate::db::time::format_timestamp(now))
        .bind(crate::db::time::format_timestamp(now))
        .execute(&self.pool)
        .await?;

        Ok(Session {
            id: 0,
            admin_id,
            token_hash: token_hash.to_string(),
            user_agent: user_agent.map(str::to_string),
            ip_address: ip_address.map(str::to_string),
            expires_at,
            created_at: now,
            last_used_at: now,
        })
    }

    async fn find_valid_session(&self, token_hash: &str) -> AppResult<Option<Session>> {
        let row = sqlx::query(
            "SELECT id, admin_id, token_hash, user_agent, ip_address, expires_at, created_at, last_used_at \
             FROM admin_session WHERE token_hash = ? AND expires_at > ?",
        )
        .bind(token_hash)
        .bind(crate::db::time::format_timestamp(Utc::now()))
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => Ok(Some(Session {
                id: row_i64(&r, "id")?,
                admin_id: row_i64(&r, "admin_id")?,
                token_hash: row_string(&r, "token_hash")?,
                user_agent: row_opt_string(&r, "user_agent")?,
                ip_address: row_opt_string(&r, "ip_address")?,
                expires_at: row_timestamp(&r, "expires_at")?,
                created_at: row_timestamp(&r, "created_at")?,
                last_used_at: row_timestamp(&r, "last_used_at")?,
            })),
            None => Ok(None),
        }
    }

    async fn delete_session(&self, token_hash: &str) -> AppResult<()> {
        sqlx::query("DELETE FROM admin_session WHERE token_hash = ?")
            .bind(token_hash)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn purge_expired_sessions(&self) -> AppResult<u64> {
        let result = sqlx::query("DELETE FROM admin_session WHERE expires_at <= ?")
            .bind(crate::db::time::format_timestamp(Utc::now()))
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected())
    }

    async fn touch_session(&self, id: SessionId) -> AppResult<()> {
        sqlx::query("UPDATE admin_session SET last_used_at = ? WHERE id = ?")
            .bind(crate::db::time::format_timestamp(Utc::now()))
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

/// SQLx 版站点配置仓储。
pub struct SqlxSiteConfigRepository {
    pool: sqlx::SqlitePool,
}

impl SqlxSiteConfigRepository {
    pub fn new(pool: sqlx::SqlitePool) -> Self {
        Self { pool }
    }

    /// 把数据库行还原成模型。
    fn map_row(row: &SqliteRow) -> AppResult<SiteConfig> {
        let social_json = row_opt_string(row, "social_links")?.unwrap_or_else(|| "[]".to_string());
        let social_links: Vec<crate::models::SocialLink> =
            serde_json::from_str(&social_json).unwrap_or_default();

        let content = SiteConfigContent {
            site_name: row_string(row, "site_name")?,
            logo_url: row_opt_string(row, "logo_url")?,
            avatar_url: row_opt_string(row, "avatar_url")?,
            slogan: row_opt_string(row, "slogan")?,
            seo_description: row_opt_string(row, "seo_description")?,
            footer_copyright: row_opt_string(row, "footer_copyright")?,
            icp_number: row_opt_string(row, "icp_number")?,
            about_md: row_opt_string(row, "about_md")?,
            email: row_opt_string(row, "email")?,
            social_links,
            home: crate::models::HomeSettings {
                show_blog: row_opt_bool(row, "home_show_blog")?.unwrap_or(true),
                show_drive: row_opt_bool(row, "home_show_drive")?.unwrap_or(true),
                blog_count: row_opt_i64(row, "home_blog_count")?.unwrap_or(5) as i32,
                drive_count: row_opt_i64(row, "home_drive_count")?.unwrap_or(5) as i32,
            },
        };

        Ok(SiteConfig {
            id: row_i64(row, "id")?,
            status: ConfigStatus::from_str_lossy(&row_string(row, "status")?),
            version: row_i64(row, "version")? as i32,
            content,
            published_at: row_opt_timestamp(row, "published_at")?,
            created_at: row_timestamp(row, "created_at")?,
            updated_at: row_timestamp(row, "updated_at")?,
        })
    }

    /// 取下一个版本号：草稿与已发布共用同一计数器。
    async fn next_version(&self) -> AppResult<i32> {
        let row = sqlx::query("SELECT MAX(version) AS max_version FROM site_config")
            .fetch_one(&self.pool)
            .await?;
        let max = row_opt_i64(&row, "max_version")?.unwrap_or(0);
        Ok(max as i32 + 1)
    }
}

#[async_trait]
impl SiteConfigRepository for SqlxSiteConfigRepository {
    async fn get_draft(&self) -> AppResult<Option<SiteConfig>> {
        let row = sqlx::query(
            "SELECT id, status, version, site_name, logo_url, avatar_url, slogan, seo_description, \
                    footer_copyright, icp_number, about_md, email, social_links, \
                    home_show_blog, home_show_drive, home_blog_count, home_drive_count, \
                    published_at, created_at, updated_at \
             FROM site_config WHERE status = 'draft' ORDER BY version DESC LIMIT 1",
        )
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => Ok(Some(Self::map_row(&r)?)),
            None => Ok(None),
        }
    }

    async fn get_published(&self) -> AppResult<Option<SiteConfig>> {
        let row = sqlx::query(
            "SELECT id, status, version, site_name, logo_url, avatar_url, slogan, seo_description, \
                    footer_copyright, icp_number, about_md, email, social_links, \
                    home_show_blog, home_show_drive, home_blog_count, home_drive_count, \
                    published_at, created_at, updated_at \
             FROM site_config WHERE status = 'published' ORDER BY version DESC LIMIT 1",
        )
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => Ok(Some(Self::map_row(&r)?)),
            None => Ok(None),
        }
    }

    async fn save_draft(&self, content: &SiteConfigContent) -> AppResult<SiteConfig> {
        let social_json = serde_json::to_string(&content.social_links)
            .map_err(|e| AppError::Internal(format!("序列化社交链接失败：{e}")))?;
        let now = Utc::now();

        let existing = self.get_draft().await?;

        if let Some(draft) = existing {
            sqlx::query(
                "UPDATE site_config SET site_name = ?, logo_url = ?, avatar_url = ?, slogan = ?, \
                        seo_description = ?, footer_copyright = ?, icp_number = ?, about_md = ?, \
                        email = ?, social_links = ?, home_show_blog = ?, home_show_drive = ?, \
                        home_blog_count = ?, home_drive_count = ?, updated_at = ? \
                 WHERE id = ?",
            )
            .bind(&content.site_name)
            .bind(&content.logo_url)
            .bind(&content.avatar_url)
            .bind(&content.slogan)
            .bind(&content.seo_description)
            .bind(&content.footer_copyright)
            .bind(&content.icp_number)
            .bind(&content.about_md)
            .bind(&content.email)
            .bind(&social_json)
            .bind(content.home.show_blog)
            .bind(content.home.show_drive)
            .bind(content.home.blog_count)
            .bind(content.home.drive_count)
            .bind(crate::db::time::format_timestamp(now))
            .bind(draft.id)
            .execute(&self.pool)
            .await?;

            return self.get_draft().await?.ok_or_else(|| {
                AppError::Internal("更新草稿后读不到草稿行".to_string())
            });
        }

        let version = self.next_version().await?;
        sqlx::query(
            "INSERT INTO site_config \
             (status, version, site_name, logo_url, avatar_url, slogan, seo_description, \
              footer_copyright, icp_number, about_md, email, social_links, \
              home_show_blog, home_show_drive, home_blog_count, home_drive_count, \
              created_at, updated_at) \
             VALUES ('draft', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(version)
        .bind(&content.site_name)
        .bind(&content.logo_url)
        .bind(&content.avatar_url)
        .bind(&content.slogan)
        .bind(&content.seo_description)
        .bind(&content.footer_copyright)
        .bind(&content.icp_number)
        .bind(&content.about_md)
        .bind(&content.email)
        .bind(&social_json)
        .bind(content.home.show_blog)
        .bind(content.home.show_drive)
        .bind(content.home.blog_count)
        .bind(content.home.drive_count)
        .bind(crate::db::time::format_timestamp(now))
        .bind(crate::db::time::format_timestamp(now))
        .execute(&self.pool)
        .await?;

        self.get_draft()
            .await?
            .ok_or_else(|| AppError::Internal("创建草稿后读不到草稿行".to_string()))
    }

    async fn publish_draft(&self) -> AppResult<SiteConfig> {
        let draft = self.get_draft().await?.ok_or_else(|| {
            AppError::business_with(ErrorCode::ValidationFailed, "站点配置尚未发布")
        })?;

        let version = self.next_version().await?;
        let now = Utc::now();
        let social_json = serde_json::to_string(&draft.content.social_links)
            .map_err(|e| AppError::Internal(format!("序列化社交链接失败：{e}")))?;

        sqlx::query(
            "INSERT INTO site_config \
             (status, version, site_name, logo_url, avatar_url, slogan, seo_description, \
              footer_copyright, icp_number, about_md, email, social_links, \
              home_show_blog, home_show_drive, home_blog_count, home_drive_count, \
              published_at, created_at, updated_at) \
             VALUES ('published', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(version)
        .bind(&draft.content.site_name)
        .bind(&draft.content.logo_url)
        .bind(&draft.content.avatar_url)
        .bind(&draft.content.slogan)
        .bind(&draft.content.seo_description)
        .bind(&draft.content.footer_copyright)
        .bind(&draft.content.icp_number)
        .bind(&draft.content.about_md)
        .bind(&draft.content.email)
        .bind(&social_json)
        .bind(draft.content.home.show_blog)
        .bind(draft.content.home.show_drive)
        .bind(draft.content.home.blog_count)
        .bind(draft.content.home.drive_count)
        .bind(crate::db::time::format_timestamp(now))
        .bind(crate::db::time::format_timestamp(now))
        .bind(crate::db::time::format_timestamp(now))
        .execute(&self.pool)
        .await?;

        self.get_published()
            .await?
            .ok_or_else(|| AppError::Internal("发布后读不到已发布行".to_string()))
    }

    async fn delete_draft(&self) -> AppResult<bool> {
        let result = sqlx::query("DELETE FROM site_config WHERE status = 'draft'")
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() > 0)
    }
}
