//! 站点配置服务。
//!
//! 草稿 / 发布双版本：前台读 `published`，后台编辑 `draft`。
//! 发布 = 插入一条新的 published 行，旧版本保留为历史。
//!
//! 按职责拆成几个子模块：
//!
//! | 模块 | 职责 |
//! | --- | --- |
//! | [`content`] | 字段级校验（长度、格式、URL） |
//! | [`links`] | 社交链接的 id 分配与校验 |
//! | [`compare`] | 草稿与已发布版本的差异比较 |

use chrono::Utc;
use sqlx::SqlitePool;

use crate::error::{AppError, ErrorCode};
use crate::models::{ConfigStatus, SiteConfig, SiteConfigContent};
use crate::repositories::sqlx::SqlxSiteConfigRepository;
use crate::repositories::SiteConfigRepository;
use crate::services::{drive::DriveService, drive_logo, media_ref::MediaRefService};

pub mod compare;
pub mod content;
pub mod links;

#[cfg(test)]
mod tests_compare;
#[cfg(test)]
mod tests_content;
#[cfg(test)]
mod tests_ids;
#[cfg(test)]
mod tests_links;

pub use compare::{default_home, has_unpublished_changes};
pub use content::validate_content;
pub use links::{
    assign_social_link_ids, is_valid_social_link_id, validate_social_link, validate_social_links,
    visible_links,
};

/// 站点配置业务。
#[derive(Clone)]
pub struct SiteConfigService {
    pool: SqlitePool,
    /// 站点配置服务 —— 解析 Logo / 头像的网盘节点引用时要用。
    drive: DriveService,
    /// 媒体引用服务（设置项引用同步）。
    media_ref: MediaRefService,
}

impl SiteConfigService {
    pub fn new(pool: SqlitePool, drive: DriveService, media_ref: MediaRefService) -> Self {
        Self {
            pool,
            drive,
            media_ref,
        }
    }

    /// 读已发布配置（前台用）。
    ///
    /// 没发布过返回 `10003` + 404 —— 这是全新部署的正常状态，不是故障。
    ///
    /// `logo_url` / `avatar_url` 是**计算值**（数据模型 §5.2）——
    /// 有 `*_node_id` 时按优先级解析成网盘文件地址。
    pub async fn published(&self) -> Result<SiteConfig, AppError> {
        let repo = SqlxSiteConfigRepository::new(self.pool.clone());
        let mut config = repo.get_published().await?.ok_or_else(|| {
            AppError::business_with(ErrorCode::ResourceNotVisible, "站点配置尚未发布")
        })?;

        let (logo, avatar) = self.resolve_asset_urls(&config.content).await?;
        config.content.logo_url = logo;
        config.content.avatar_url = avatar;

        Ok(config)
    }

    /// 读草稿配置（后台用）。
    ///
    /// 草稿不存在时返回基于已发布版本派生的内容，**不落库**。
    pub async fn draft(&self) -> Result<SiteConfig, AppError> {
        let repo = SqlxSiteConfigRepository::new(self.pool.clone());

        let mut draft = match repo.get_draft().await? {
            Some(d) => d,
            None => {
                let published = repo.get_published().await?.ok_or_else(|| {
                    AppError::business_with(ErrorCode::ResourceNotVisible, "站点配置尚未发布")
                })?;

                // 派生一份草稿，不写库 —— 直到前端第一次保存才创建草稿行。
                let now = Utc::now();
                SiteConfig {
                    id: published.id,
                    status: ConfigStatus::Draft,
                    version: published.version,
                    content: published.content,
                    published_at: None,
                    created_at: now,
                    updated_at: now,
                }
            }
        };

        let (logo, avatar) = self.resolve_asset_urls(&draft.content).await?;
        draft.content.logo_url = logo;
        draft.content.avatar_url = avatar;

        Ok(draft)
    }

    /// 解析 Logo / 头像的最终地址。
    ///
    /// 优先级见数据模型 §5.2：有 `*_node_id` 用网盘地址，
    /// 否则用库里存的 `*_url`，都没有就是 `None`（前端显示文字 Logo）。
    async fn resolve_asset_urls(
        &self,
        content: &SiteConfigContent,
    ) -> Result<(Option<String>, Option<String>), AppError> {
        drive_logo::resolve_asset_urls(
            &self.drive,
            content.logo_node_id,
            content.avatar_node_id,
            content.logo_url.as_deref(),
            content.avatar_url.as_deref(),
        )
        .await
    }

    /// 判断草稿是独立编辑的还是从已发布版本派生的。
    ///
    /// 草稿行存在 = 独立编辑（`draft`）；不存在 = 派生（`published`）。
    pub async fn draft_source(&self) -> Result<&'static str, AppError> {
        let repo = SqlxSiteConfigRepository::new(self.pool.clone());
        if repo.get_draft().await?.is_some() {
            Ok("draft")
        } else {
            Ok("published")
        }
    }

    /// 保存草稿。整表覆盖，PUT 语义。
    pub async fn save_draft(&self, content: &SiteConfigContent) -> Result<SiteConfig, AppError> {
        validate_content(content)?;

        // `logo_node_id` / `avatar_node_id` 有值时必须指向一个**对访客可见**的文件。
        // 理由：Logo 要展示给所有访客 —— 指向私有节点会让访客看到裂图。
        // 校验失败报 `10003`（数据模型 §2.6）。
        self.validate_asset_nodes(content).await?;

        let repo = SqlxSiteConfigRepository::new(self.pool.clone());

        // 社交链接的 id 由服务端分配 —— 契约 §2.3。
        // 先读旧草稿，认出哪些条目是"已有的"，其余一律当新条目分配新 id。
        let existing_ids = self.existing_link_ids().await;
        let content = assign_social_link_ids(content, &existing_ids);

        // 先记旧草稿 ID：保存草稿可能覆盖同一行，旧引用要按旧 ID 清掉。
        let previous_draft_id = repo.get_draft().await?.map(|d| d.id);
        let saved = repo.save_draft(&content).await?;
        if let Some(old_id) = previous_draft_id.filter(|id| *id != saved.id) {
            self.media_ref.remove_settings(old_id).await?;
        }

        // R-04：Logo / 头像（含 URL 形态）都计入媒体引用。
        self.media_ref
            .sync_settings(
                saved.id,
                saved.content.logo_node_id,
                saved.content.avatar_node_id,
                saved.content.logo_url.as_deref(),
                saved.content.avatar_url.as_deref(),
            )
            .await?;

        Ok(saved)
    }

    /// 校验 Logo / 头像的网盘节点引用。
    ///
    /// 节点必须存在、对访客可见、且是文件。
    async fn validate_asset_nodes(&self, content: &SiteConfigContent) -> Result<(), AppError> {
        if content.logo_node_id.is_none() && content.avatar_node_id.is_none() {
            return Ok(());
        }

        // 解析一遍就够了 —— 解析函数内部就是"存在 + 可见 + 是文件"的完整校验。
        drive_logo::resolve_asset_urls(
            &self.drive,
            content.logo_node_id,
            content.avatar_node_id,
            content.logo_url.as_deref(),
            content.avatar_url.as_deref(),
        )
        .await?;

        Ok(())
    }

    /// 读当前草稿（已发布版本也算）里已存在的社交链接 id。
    ///
    /// 用于区分"前端回传了已有条目"与"前端新增了条目"。
    async fn existing_link_ids(&self) -> Vec<String> {
        let repo = SqlxSiteConfigRepository::new(self.pool.clone());

        let source = match repo.get_draft().await {
            Ok(Some(draft)) => Some(draft.content),
            _ => repo.get_published().await.ok().flatten().map(|p| p.content),
        };

        match source {
            Some(content) => content
                .social_links
                .iter()
                .filter_map(|l| l.id.clone())
                .collect(),
            None => Vec::new(),
        }
    }

    /// 发布草稿。
    pub async fn publish(&self) -> Result<SiteConfig, AppError> {
        let repo = SqlxSiteConfigRepository::new(self.pool.clone());

        let draft = match repo.get_draft().await? {
            Some(d) => d,
            None => {
                // 没有草稿：基于已发布版本派生一份再发布。
                let published = repo.get_published().await?.ok_or_else(|| {
                    AppError::business_with(ErrorCode::ResourceNotVisible, "站点配置尚未发布")
                })?;
                published
            }
        };

        // 发布前再校验一次，草稿可能被绕过 service 层直接改过。
        validate_content(&draft.content)?;

        let draft_id = draft.id;
        let published = repo.publish_draft().await?;

        // 发布后草稿行并回已发布行：草稿 ID 的旧引用要清掉，
        // 再给已发布行记一份，避免同一 Logo 被重复统计成两条。
        self.media_ref.remove_settings(draft_id).await?;

        self.media_ref
            .sync_settings(
                published.id,
                published.content.logo_node_id,
                published.content.avatar_node_id,
                published.content.logo_url.as_deref(),
                published.content.avatar_url.as_deref(),
            )
            .await?;

        Ok(published)
    }

    /// 放弃草稿，回到已发布版本。
    pub async fn reset_draft(&self) -> Result<SiteConfig, AppError> {
        let repo = SqlxSiteConfigRepository::new(self.pool.clone());

        // 先确认有已发布版本可回退。
        if repo.get_published().await?.is_none() {
            return Err(AppError::business_with(
                ErrorCode::ResourceNotVisible,
                "站点配置尚未发布",
            ));
        }

        repo.delete_draft().await?;
        self.draft().await
    }
}
