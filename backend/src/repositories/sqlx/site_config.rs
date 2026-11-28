//! 站点配置的 SQLx 数据访问实现。
//!
//! 单独成文件是因为这块的并发约束特别强：
//! 版本号分配必须原子、单草稿约束必须能识别 —— 混在大事务文件里
//! 容易被当成"普通 CRUD"改坏。

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::sqlite::SqliteRow;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::models::{ConfigStatus, SiteConfig, SiteConfigContent};
use crate::repositories::SiteConfigRepository;

use super::{
    is_single_draft_violation, row_i64, row_opt_bool, row_opt_i64, row_opt_string,
    row_opt_timestamp, row_string, row_timestamp,
};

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
            logo_node_id: row_opt_i64(row, "logo_node_id")?,
            avatar_node_id: row_opt_i64(row, "avatar_node_id")?,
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

    /// 原子地插入一行站点配置，版本号在**同一条语句内**算出来。
    ///
    /// 旧实现是"先 `SELECT MAX(version)`，再 `INSERT`" —— 这两步之间没有
    /// 事务也没有锁，两个并发请求会读到同一个 max、算出同一个版本号，
    /// 后到的那条撞 `UNIQUE (status, version)` 约束报 503。
    /// 生产环境实测 20 个并发发布有 12 个这么挂的。
    ///
    /// 现在版本号由 `INSERT ... SELECT COALESCE(MAX(version), 0) + 1 FROM site_config`
    /// 在**同一条语句**里算出来。SQLite 执行写语句时会先拿写锁，
    /// 子查询在这个锁的保护下物化，所以"读 max"和"写入"是原子的 ——
    /// 不需要额外的锁或重试。
    ///
    /// 同表 `INSERT ... SELECT` 在 SQLite 里是允许的：子查询在插入前物化，
    /// 不会看到自己刚插进去的行。
    ///
    /// `status` 传 `&str`，由调用方保证是 `'draft'` / `'published'`。
    ///
    /// 返回**原始的 `sqlx::Error`** 而不是 `AppError`：
    /// 调用方要区分"撞了唯一约束"（可以退回改成更新）和其它错误，
    /// 错误码转换交给上层统一做。
    async fn insert_with_next_version(
        &self,
        status: &str,
        content: &SiteConfigContent,
        social_json: &str,
        published_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Result<i64, sqlx::Error> {
        let now_str = crate::db::time::format_timestamp(now);
        let published_at_str = published_at.map(crate::db::time::format_timestamp);

        let result = sqlx::query(
            "INSERT INTO site_config \
             (status, version, site_name, logo_url, avatar_url, logo_node_id, avatar_node_id, \
              slogan, seo_description, \
              footer_copyright, icp_number, about_md, email, social_links, \
              home_show_blog, home_show_drive, home_blog_count, home_drive_count, \
              published_at, created_at, updated_at) \
             SELECT ?1, COALESCE(MAX(version), 0) + 1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, \
                    ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?19 \
             FROM site_config",
        )
        .bind(status)
        .bind(&content.site_name)
        .bind(&content.logo_url)
        .bind(&content.avatar_url)
        .bind(content.logo_node_id)
        .bind(content.avatar_node_id)
        .bind(&content.slogan)
        .bind(&content.seo_description)
        .bind(&content.footer_copyright)
        .bind(&content.icp_number)
        .bind(&content.about_md)
        .bind(&content.email)
        .bind(social_json)
        .bind(content.home.show_blog)
        .bind(content.home.show_drive)
        .bind(content.home.blog_count)
        .bind(content.home.drive_count)
        .bind(published_at_str)
        .bind(&now_str)
        .execute(&self.pool)
        .await?;

        Ok(result.last_insert_rowid())
    }

    /// 按主键读一行站点配置。
    ///
    /// 并发发布时用它读回"自己刚插入的那一行" ——
    /// 读"version 最大的 published"会读到别人的行。
    async fn get_by_id(&self, id: i64) -> AppResult<Option<SiteConfig>> {
        let row = sqlx::query(
            "SELECT id, status, version, site_name, logo_url, avatar_url, \
                    logo_node_id, avatar_node_id, slogan, seo_description, \
                    footer_copyright, icp_number, about_md, email, social_links, \
                    home_show_blog, home_show_drive, home_blog_count, home_drive_count, \
                    published_at, created_at, updated_at \
             FROM site_config WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => Ok(Some(Self::map_row(&r)?)),
            None => Ok(None),
        }
    }

    /// 原地更新草稿行。
    ///
    /// 草稿是"固定最多一行"的设计 —— 存在就更新，不存在才新建。
    async fn update_draft(
        &self,
        id: i64,
        content: &SiteConfigContent,
        social_json: &str,
        now: DateTime<Utc>,
    ) -> AppResult<()> {
        sqlx::query(
            "UPDATE site_config SET site_name = ?, logo_url = ?, avatar_url = ?, \
                    logo_node_id = ?, avatar_node_id = ?, slogan = ?, \
                    seo_description = ?, footer_copyright = ?, icp_number = ?, about_md = ?, \
                    email = ?, social_links = ?, home_show_blog = ?, home_show_drive = ?, \
                    home_blog_count = ?, home_drive_count = ?, updated_at = ? \
             WHERE id = ?",
        )
        .bind(&content.site_name)
        .bind(&content.logo_url)
        .bind(&content.avatar_url)
        .bind(content.logo_node_id)
        .bind(content.avatar_node_id)
        .bind(&content.slogan)
        .bind(&content.seo_description)
        .bind(&content.footer_copyright)
        .bind(&content.icp_number)
        .bind(&content.about_md)
        .bind(&content.email)
        .bind(social_json)
        .bind(content.home.show_blog)
        .bind(content.home.show_drive)
        .bind(content.home.blog_count)
        .bind(content.home.drive_count)
        .bind(crate::db::time::format_timestamp(now))
        .bind(id)
        .execute(&self.pool)
        .await?;

        Ok(())
    }
}

#[async_trait]
impl SiteConfigRepository for SqlxSiteConfigRepository {
    async fn get_draft(&self) -> AppResult<Option<SiteConfig>> {
        let row = sqlx::query(
            "SELECT id, status, version, site_name, logo_url, avatar_url, \
                    logo_node_id, avatar_node_id, slogan, seo_description, \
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
            "SELECT id, status, version, site_name, logo_url, avatar_url, \
                    logo_node_id, avatar_node_id, slogan, seo_description, \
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

        // 草稿存在就原地更新。这是常规路径。
        if let Some(draft) = self.get_draft().await? {
            self.update_draft(draft.id, content, &social_json, now)
                .await?;

            return self
                .get_draft()
                .await?
                .ok_or_else(|| AppError::Internal("更新草稿后读不到草稿行".to_string()));
        }

        // 草稿不存在 —— 新建。版本号在同一句 SQL 里算出来
        // （见 insert_with_next_version），不再是"先读 MAX 再插入"，
        // 后者在并发下会算出重复版本号。
        match self
            .insert_with_next_version("draft", content, &social_json, None, now)
            .await
        {
            Ok(_) => {}
            // 并发首次保存：另一个请求刚把草稿建出来了。
            // 撞的是"最多一行草稿"的部分唯一索引，不是数据错误 ——
            // 改成更新刚建出来的那行，两边都成功。
            Err(e) if is_single_draft_violation(&e) => {
                let draft = self
                    .get_draft()
                    .await?
                    .ok_or_else(|| AppError::Internal("草稿创建冲突后读不到草稿行".to_string()))?;
                self.update_draft(draft.id, content, &social_json, now)
                    .await?;
            }
            Err(e) => return Err(e.into()),
        }

        self.get_draft()
            .await?
            .ok_or_else(|| AppError::Internal("创建草稿后读不到草稿行".to_string()))
    }

    async fn publish_draft(&self) -> AppResult<SiteConfig> {
        let draft = self.get_draft().await?.ok_or_else(|| {
            AppError::business_with(ErrorCode::ValidationFailed, "站点配置尚未发布")
        })?;

        let now = Utc::now();
        let social_json = serde_json::to_string(&draft.content.social_links)
            .map_err(|e| AppError::Internal(format!("序列化社交链接失败：{e}")))?;

        // 发布 = 插入一条新的 published 行，旧版本保留为历史。
        // 草稿行不动 —— 放弃草稿是另一个接口的职责。
        //
        // 版本号在同一句 SQL 里算出来（见 insert_with_next_version），
        // 并发发布时不会算出重复版本号撞唯一约束。
        // 返回**自己刚插入的那一行**，不是"当前 version 最大的 published"。
        // 后者在并发下是错的：另一个请求可能已经插了更高版本，
        // 于是本请求报出的版本号跟实际落库的那一行对不上 ——
        // 前端拿到的 version 与库里存的版本会不一致。
        let id = self
            .insert_with_next_version("published", &draft.content, &social_json, Some(now), now)
            .await?;

        self.get_by_id(id)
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
