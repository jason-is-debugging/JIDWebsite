//! 后台文章的入参与结果类型。
//!
//! 单独成文件 —— 这些类型被 handler 直接构造。

use crate::models::blog::{ArticleSource, BatchAction, CategoryId, TagId, Visibility};

/// 创建文章的入参。
#[derive(Debug, Clone)]
pub struct CreateArticleParams {
    pub title: String,
    /// 手填别名。`None` = 自动生成。
    pub slug: Option<String>,
    /// 摘要。`None` = 从正文自动截取。
    pub summary: Option<String>,
    pub content_md: String,
    pub cover_node_id: Option<i64>,
    /// 外部封面地址（逃生舱）。
    pub cover_url: Option<String>,
    pub category_id: Option<CategoryId>,
    pub visibility: Visibility,
    pub is_top: bool,
    pub source: ArticleSource,
    /// 标签 ID 列表。空 = 不绑标签。
    pub tag_ids: Vec<TagId>,
}

/// 更新文章的入参。
#[derive(Debug, Clone)]
pub struct UpdateArticleParams {
    pub title: String,
    /// 手填别名。`None` = 保持原样。
    pub slug: Option<String>,
    /// 摘要。`None` = 保持原样（不自动重算）。
    pub summary: Option<String>,
    pub content_md: String,
    pub cover_node_id: Option<i64>,
    pub cover_url: Option<String>,
    pub category_id: Option<CategoryId>,
    pub visibility: Visibility,
    pub is_top: bool,
    /// 客户端提交的版本号。**必须带上**。
    pub revision: i64,
    /// 标签 ID 列表。`None` = 不动标签。
    pub tag_ids: Option<Vec<TagId>>,
}

/// 批量操作的入参。
#[derive(Debug, Clone)]
pub struct BatchParams {
    pub action: BatchAction,
    pub article_ids: Vec<i64>,
    /// `set_visibility` 的目标可见性。
    pub visibility: Option<Visibility>,
    /// `set_category` 的目标分类。`None` = 置为未分类。
    pub category_id: Option<CategoryId>,
    /// `set_tags` 的目标标签。
    pub tag_ids: Option<Vec<TagId>>,
}

/// 创建文章的返回值。
#[derive(Debug, Clone)]
pub struct CreatedArticle {
    pub id: i64,
    pub slug: String,
    pub revision: i64,
    /// 警告（如标签同名）。不阻断操作。
    pub warnings: Vec<String>,
}
