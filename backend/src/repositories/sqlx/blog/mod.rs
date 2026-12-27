//! 博客的数据访问。
//!
//! 这一层只管读写，不含业务判断。
//!
//! **可见性过滤在 SQL 层完成**（项目基线：集合查询按角色过滤要在数据库层做）。
//! 访客侧一律 `WHERE a.visibility = 'public'`；后台侧按草稿开关与筛选器拼条件。
//!
//! 按职责拆成几个子模块：
//!
//! | 模块 | 职责 |
//! | --- | --- |
//! | [`common`] | 公共工具：标签筛选 SQL 片段、LIKE 转义、标签集合同步 |
//! | [`article_read`] | 文章读取：访客列表、详情、计数 |
//! | [`article_admin_read`] | 后台视角的文章读取：列表、可见性计数、相邻文章 |
//! | [`article_write`] | 文章写入：创建、更新、删除、批量 |
//! | [`article_mutate`] | 文章流转：可见性、置顶、阅读量 |
//! | [`search`] | 全文检索：FTS5 模式与 LIKE 降级模式 |
//! | [`taxonomy`] | 分类的读写 |
//! | [`tag`] | 标签的读写 |
//! | [`views`] | 阅读量去重记录与计数 |
//! | [`visitor`] | 访客身份的归一化与哈希（纯逻辑，可单独测） |

use sqlx::SqlitePool;

use crate::error::AppResult;
use crate::models::blog::{Article, Category, Tag};

mod article_admin_read;
mod article_mutate;
mod article_read;
mod article_write;
pub mod common;
mod search;
mod stage4_queries;
mod tag;
mod taxonomy;
pub mod views;
mod visitor;

pub use article_read::{AdminArticleListQuery, ArticleListQuery, SearchQuery, VisibilityCounts};
pub use article_write::{NewArticle, UpdateArticle};
pub use tag::TagWithCounts;
pub use taxonomy::CategoryWithCounts;
pub use taxonomy::{NewCategory, NewTag, UpdateCategory, UpdateTag};
pub use visitor::{generate_cookie_value, ip_hash, normalize_ip, visitor_hash};

/// 分类计数。两个数口径不同，**不能混用**。
#[derive(Debug, Clone, Copy, Default)]
pub struct CategoryCounts {
    /// 公开文章数。访客侧只下发这个。
    pub article_count: i64,
    /// 全部文章数（含 private + draft）。后台专用。
    pub article_count_all: i64,
}

/// 标签计数。同 [`CategoryCounts`] 的口径。
#[derive(Debug, Clone, Copy, Default)]
pub struct TagCounts {
    pub article_count: i64,
    pub article_count_all: i64,
}

/// 博客仓储。
pub struct SqlxBlogRepository {
    pub(crate) pool: SqlitePool,
}

impl SqlxBlogRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

/// 把数据库行映射成文章。
pub(crate) fn map_article(row: &sqlx::sqlite::SqliteRow) -> AppResult<Article> {
    use crate::repositories::sqlx::{row_i64, row_opt_i64, row_opt_string, row_string};

    Ok(Article {
        id: row_i64(row, "id")?,
        title: row_string(row, "title")?,
        slug: row_string(row, "slug")?,
        // summary 存空串而不是 NULL（数据模型 §2.1.2）。
        summary: row_opt_string(row, "summary")?.unwrap_or_default(),
        content_md: row_string(row, "content_md")?,
        cover_node_id: row_opt_i64(row, "cover_node_id")?,
        cover_url: row_opt_string(row, "cover_url")?,
        category_id: row_opt_i64(row, "category_id")?,
        visibility: crate::models::blog::Visibility::from_str_lossy(&row_string(
            row,
            "visibility",
        )?),
        is_top: row_i64(row, "is_top")? != 0,
        view_count: row_i64(row, "view_count")?,
        published_at: crate::repositories::sqlx::row_opt_timestamp(row, "published_at")?,
        source: crate::models::blog::ArticleSource::from_str_lossy(&row_string(row, "source")?),
        revision: row_i64(row, "revision")?,
        created_at: crate::repositories::sqlx::row_timestamp(row, "created_at")?,
        updated_at: crate::repositories::sqlx::row_timestamp(row, "updated_at")?,
    })
}

/// 把数据库行映射成分类。
pub(crate) fn map_category(row: &sqlx::sqlite::SqliteRow) -> AppResult<Category> {
    use crate::repositories::sqlx::{row_i64, row_opt_i64, row_opt_string, row_string};

    Ok(Category {
        id: row_i64(row, "id")?,
        name: row_string(row, "name")?,
        slug: row_string(row, "slug")?,
        description: row_opt_string(row, "description")?,
        sort_order: row_i64(row, "sort_order")? as i32,
        cover_node_id: row_opt_i64(row, "cover_node_id")?,
        created_at: crate::repositories::sqlx::row_timestamp(row, "created_at")?,
        updated_at: crate::repositories::sqlx::row_timestamp(row, "updated_at")?,
    })
}

/// 把数据库行映射成标签。
pub(crate) fn map_tag(row: &sqlx::sqlite::SqliteRow) -> AppResult<Tag> {
    use crate::repositories::sqlx::{row_i64, row_string};

    Ok(Tag {
        id: row_i64(row, "id")?,
        name: row_string(row, "name")?,
        slug: row_string(row, "slug")?,
        color: crate::models::blog::TagColor::from_str_lossy(&row_string(row, "color")?),
        created_at: crate::repositories::sqlx::row_timestamp(row, "created_at")?,
        updated_at: crate::repositories::sqlx::row_timestamp(row, "updated_at")?,
    })
}

/// 判断 SQL 错误是否是唯一约束冲突。
///
/// 唯一约束是并发场景下唯一可靠的防线 —— 应用层的"先查后插"都查不到冲突，
/// UNIQUE 拦得住第二个。
pub(crate) fn is_unique_violation(err: &sqlx::Error) -> bool {
    match err {
        sqlx::Error::Database(db_err) => {
            let msg = db_err.message().to_lowercase();
            msg.contains("unique") || msg.contains("duplicate")
        }
        _ => false,
    }
}
