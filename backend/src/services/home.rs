//! 首页聚合区块的 service 逻辑。
//!
//! H-01 ~ H-04：
//! - 两个区块各自独立查询，由 handler 用 `join!` 并发调用；
//! - 任一方失败只把该区块置为 `error`，不影响另一方（失败隔离）；
//! - 条数与显隐取已发布站点配置的 `home` 字段，未发布时用默认值（5 / 5）。

use serde::Serialize;
use sqlx::Row;

use crate::error::AppResult;
use crate::models::HomeSettings;
use crate::repositories::sqlx::{HomeFile, SqlxBlogRepository, SqlxDriveRepository};
use crate::services::blog::ArticleBrief;
use crate::services::config_service::default_home;
use crate::services::drive::DriveService;

/// 首页最新博客区块的响应。
#[derive(Debug, Clone, Serialize)]
pub struct HomeBlogBlock {
    pub visible: bool,
    pub items: Vec<ArticleBrief>,
    /// 区块自身失败时为 `Some(错误信息)`；成功时为 `None`。
    pub error: Option<String>,
}

/// 首页最新文件区块的响应。
#[derive(Debug, Clone, Serialize)]
pub struct HomeDriveBlock {
    pub visible: bool,
    pub items: Vec<HomeFileItem>,
    pub error: Option<String>,
}

/// 首页「最新文件」条目。
#[derive(Debug, Clone, Serialize)]
pub struct HomeFileItem {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub size: i64,
    pub mime: Option<String>,
    /// 所属路径（不含自身文件名），根目录直属文件为空串。
    pub parent_path: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub download_url: String,
    pub content_url: String,
}

impl From<&HomeFile> for HomeFileItem {
    fn from(file: &HomeFile) -> Self {
        Self {
            id: file.node.id,
            name: file.node.name.clone(),
            kind: file.node.kind.as_str().to_string(),
            size: file.node.size,
            mime: file.node.mime.clone(),
            parent_path: file.parent_path.clone(),
            created_at: file.node.created_at,
            updated_at: file.node.updated_at,
            download_url: format!("/api/drive/file/{}/download", file.node.id),
            content_url: format!("/api/drive/file/{}/content", file.node.id),
        }
    }
}

/// 取已发布配置的首页区块设置。未发布时返回默认设置。
pub async fn home_settings(blog: &crate::services::blog::BlogService) -> HomeSettings {
    match published_home(blog.pool().clone()).await {
        Ok(Some(home)) => home,
        Ok(None) | Err(_) => default_home(),
    }
}

/// 只读取已发布配置里的首页字段，避免 service 层循环依赖。
async fn published_home(pool: sqlx::SqlitePool) -> AppResult<Option<HomeSettings>> {
    let row = sqlx::query(
        "SELECT home_show_blog, home_show_drive, home_blog_count, home_drive_count \
         FROM site_config WHERE status = 'published' \
         ORDER BY version DESC LIMIT 1",
    )
    .fetch_optional(&pool)
    .await?;

    match row {
        Some(r) => Ok(Some(HomeSettings {
            show_blog: r.try_get::<i64, _>("home_show_blog").unwrap_or(1) != 0,
            show_drive: r.try_get::<i64, _>("home_show_drive").unwrap_or(1) != 0,
            blog_count: r.try_get::<i64, _>("home_blog_count").unwrap_or(5) as i32,
            drive_count: r.try_get::<i64, _>("home_drive_count").unwrap_or(5) as i32,
        })),
        None => Ok(None),
    }
}

/// 最新博客区块。置顶优先、发布时间倒序、只取公开文章。
pub async fn latest_blog_block(
    blog: &crate::services::blog::BlogService,
    home: &HomeSettings,
) -> HomeBlogBlock {
    if !home.show_blog {
        return HomeBlogBlock {
            visible: false,
            items: Vec::new(),
            error: None,
        };
    }

    let result = async {
        let articles = SqlxBlogRepository::new(blog.pool().clone())
            .list_home_articles(home.blog_count as i64)
            .await?;
        blog.to_briefs(&articles).await
    }
    .await;

    match result {
        Ok(items) => HomeBlogBlock {
            visible: true,
            items,
            error: None,
        },
        Err(e) => {
            tracing::warn!(error = %e, "首页最新博客区块查询失败");
            HomeBlogBlock {
                visible: true,
                items: Vec::new(),
                error: Some("博客区块暂时不可用".to_string()),
            }
        }
    }
}

/// 最新公开文件区块。只取实际生效为公开的文件节点。
pub async fn latest_drive_block(drive: &DriveService, home: &HomeSettings) -> HomeDriveBlock {
    if !home.show_drive {
        return HomeDriveBlock {
            visible: false,
            items: Vec::new(),
            error: None,
        };
    }

    let result = async {
        let files = SqlxDriveRepository::new(drive.pool().clone())
            .list_latest_public_files(home.drive_count as i64)
            .await?;

        // 只保留磁盘上真实存在的文件 —— 库里有盘无的幽灵节点不该出现在首页。
        let mut items = Vec::with_capacity(files.len());
        for file in &files {
            let abs = crate::services::drive_storage::absolute_path(
                drive.storage_dir(),
                &file.node.path,
            )?;
            if tokio::fs::try_exists(&abs).await.unwrap_or(false) {
                items.push(HomeFileItem::from(file));
            }
        }
        Ok::<Vec<HomeFileItem>, crate::error::AppError>(items)
    }
    .await;

    match result {
        Ok(items) => HomeDriveBlock {
            visible: true,
            items,
            error: None,
        },
        Err(e) => {
            tracing::warn!(error = %e, "首页最新文件区块查询失败");
            HomeDriveBlock {
                visible: true,
                items: Vec::new(),
                error: Some("文件区块暂时不可用".to_string()),
            }
        }
    }
}
