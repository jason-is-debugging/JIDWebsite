//! 博客模块的领域类型。
//!
//! 契约：`agent_outputs/backend-lead/阶段三-博客数据模型.md` §2.1 ~ §2.6。
//!
//! 这里只放**跨层传递**的类型与纯逻辑（slug 生成、摘要截取、字数统计）。
//! 数据库行 → model 的映射放在仓储层，model → 响应体的映射放在 service 层。

#[cfg(test)]
mod tests;

pub mod slug;
pub mod summary;
pub mod word_count;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// 文章 ID。
pub type ArticleId = i64;
/// 分类 ID。
pub type CategoryId = i64;
/// 标签 ID。
pub type TagId = i64;

/// 文章可见性。
///
/// **与网盘的 `DrivePermission` 是两套完全独立的配置** —— 取值不重叠、
/// 不映射、不联动，配置入口也分开（项目基线第 2 条）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    Public,
    Private,
    Draft,
}

impl Visibility {
    pub fn as_str(self) -> &'static str {
        match self {
            Visibility::Public => "public",
            Visibility::Private => "private",
            Visibility::Draft => "draft",
        }
    }

    /// 解析数据库里的字符串。未知值视为草稿 —— 不可见比可见安全。
    pub fn from_str_lossy(value: &str) -> Self {
        match value {
            "public" => Visibility::Public,
            "private" => Visibility::Private,
            _ => Visibility::Draft,
        }
    }

    /// 是否对访客可见。
    pub fn is_public(self) -> bool {
        matches!(self, Visibility::Public)
    }
}

/// 文章列表排序（访客侧）。
///
/// 取值是**语义**（最新 / 最早 / 最热），不是方向 ——
/// "最热"根本不是按某一列排，所以不用 `sort_by` + `sort_order` 两个参数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArticleSort {
    Latest,
    Oldest,
    Hot,
}

impl ArticleSort {
    pub fn as_str(self) -> &'static str {
        match self {
            ArticleSort::Latest => "latest",
            ArticleSort::Oldest => "oldest",
            ArticleSort::Hot => "hot",
        }
    }

    /// 解析查询参数。非法值返回 `None`（由 handler 报 `10002`）。
    pub fn from_query(value: &str) -> Option<Self> {
        match value {
            "latest" => Some(ArticleSort::Latest),
            "oldest" => Some(ArticleSort::Oldest),
            "hot" => Some(ArticleSort::Hot),
            _ => None,
        }
    }

    /// 访客侧的 `ORDER BY` 片段。
    ///
    /// **置顶优先是三种排序共同的开头**（契约访客侧 §3.1.1）。
    /// **每一段都以 `id` 收尾** —— 全序唯一，分页必然不重不漏。
    pub fn order_by(self) -> &'static str {
        match self {
            ArticleSort::Latest => {
                "a.is_top DESC, COALESCE(a.published_at, '') DESC, a.id DESC"
            }
            ArticleSort::Oldest => {
                "a.is_top DESC, COALESCE(a.published_at, '') ASC, a.id ASC"
            }
            ArticleSort::Hot => {
                "a.is_top DESC, a.view_count DESC, COALESCE(a.published_at, '') DESC, a.id DESC"
            }
        }
    }
}

/// 后台列表排序（取值与访客侧不同 —— 后台看的是"最近改了什么"）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminArticleSort {
    UpdatedAt,
    PublishedAt,
    ViewCount,
}

impl AdminArticleSort {
    pub fn as_str(self) -> &'static str {
        match self {
            AdminArticleSort::UpdatedAt => "updated_at",
            AdminArticleSort::PublishedAt => "published_at",
            AdminArticleSort::ViewCount => "view_count",
        }
    }

    pub fn from_query(value: &str) -> Option<Self> {
        match value {
            "updated_at" => Some(AdminArticleSort::UpdatedAt),
            "published_at" => Some(AdminArticleSort::PublishedAt),
            "view_count" => Some(AdminArticleSort::ViewCount),
            _ => None,
        }
    }

    /// 后台的 `ORDER BY` 片段。
    ///
    /// **不参与置顶优先**（冲突记录 B-49）—— 置顶文章堆在第一页会让
    /// 管理员找不到刚改的那篇。
    pub fn order_by(self) -> &'static str {
        match self {
            AdminArticleSort::UpdatedAt => "a.updated_at DESC, a.id DESC",
            AdminArticleSort::PublishedAt => "a.published_at DESC, a.id DESC",
            AdminArticleSort::ViewCount => {
                "a.view_count DESC, COALESCE(a.published_at, '') DESC, a.id DESC"
            }
        }
    }
}

/// 标签组合模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagMatchMode {
    /// 同时包含全部标签。每个标签一条独立 `EXISTS` 子句。
    And,
    /// 任一标签命中即可。一个 `EXISTS ... IN (...)` 子句。
    Or,
}

impl TagMatchMode {
    pub fn as_str(self) -> &'static str {
        match self {
            TagMatchMode::And => "and",
            TagMatchMode::Or => "or",
        }
    }

    pub fn from_query(value: &str) -> Option<Self> {
        match value {
            "and" => Some(TagMatchMode::And),
            "or" => Some(TagMatchMode::Or),
            _ => None,
        }
    }
}

/// 标签预设色。**封闭枚举** —— 不是自由十六进制（需求 M-16）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TagColor {
    Default,
    Primary,
    Success,
    Warning,
    Danger,
    Info,
}

impl TagColor {
    pub fn as_str(self) -> &'static str {
        match self {
            TagColor::Default => "default",
            TagColor::Primary => "primary",
            TagColor::Success => "success",
            TagColor::Warning => "warning",
            TagColor::Danger => "danger",
            TagColor::Info => "info",
        }
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value {
            "primary" => TagColor::Primary,
            "success" => TagColor::Success,
            "warning" => TagColor::Warning,
            "danger" => TagColor::Danger,
            "info" => TagColor::Info,
            _ => TagColor::Default,
        }
    }
}

/// 发布来源。`upload` 阶段四用，阶段三也接受并存进库里。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArticleSource {
    Editor,
    Upload,
}

impl ArticleSource {
    pub fn as_str(self) -> &'static str {
        match self {
            ArticleSource::Editor => "editor",
            ArticleSource::Upload => "upload",
        }
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value {
            "upload" => ArticleSource::Upload,
            _ => ArticleSource::Editor,
        }
    }
}

/// 文章记录。仓储层读出来的形态。
#[derive(Debug, Clone)]
pub struct Article {
    pub id: ArticleId,
    pub title: String,
    pub slug: String,
    /// 摘要。**存空串而不是 NULL**（数据模型 §2.1.2）。
    pub summary: String,
    pub content_md: String,
    pub cover_node_id: Option<i64>,
    /// **存储层的** `cover_url`：管理员手填的外部地址。接口层的同名字段是算出来的。
    pub cover_url: Option<String>,
    pub category_id: Option<CategoryId>,
    pub visibility: Visibility,
    pub is_top: bool,
    pub view_count: i64,
    pub published_at: Option<DateTime<Utc>>,
    pub source: ArticleSource,
    pub revision: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// 分类记录。
#[derive(Debug, Clone)]
pub struct Category {
    pub id: CategoryId,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub sort_order: i32,
    pub cover_node_id: Option<i64>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// 标签记录。
#[derive(Debug, Clone)]
pub struct Tag {
    pub id: TagId,
    pub name: String,
    pub slug: String,
    pub color: TagColor,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// 删除分类时的处理策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CategoryDeleteStrategy {
    /// 整批迁移到另一个分类。
    Migrate,
    /// 置为未分类（`category_id` 置 NULL）。
    Uncategorized,
    /// 连文章一起删。
    DeleteArticles,
}

impl CategoryDeleteStrategy {
    pub fn as_str(self) -> &'static str {
        match self {
            CategoryDeleteStrategy::Migrate => "migrate",
            CategoryDeleteStrategy::Uncategorized => "uncategorize",
            CategoryDeleteStrategy::DeleteArticles => "delete_articles",
        }
    }

    pub fn from_query(value: &str) -> Option<Self> {
        match value {
            "migrate" => Some(CategoryDeleteStrategy::Migrate),
            "uncategorize" => Some(CategoryDeleteStrategy::Uncategorized),
            "delete_articles" => Some(CategoryDeleteStrategy::DeleteArticles),
            _ => None,
        }
    }
}

/// 删除标签时的处理策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagDeleteStrategy {
    /// 仅解除关联（默认）。文章完全不受影响。
    Unbind,
    /// 连文章一起删。
    DeleteArticles,
}

impl TagDeleteStrategy {
    pub fn as_str(self) -> &'static str {
        match self {
            TagDeleteStrategy::Unbind => "unbind",
            TagDeleteStrategy::DeleteArticles => "delete_articles",
        }
    }

    pub fn from_query(value: &str) -> Option<Self> {
        match value {
            "unbind" => Some(TagDeleteStrategy::Unbind),
            "delete_articles" => Some(TagDeleteStrategy::DeleteArticles),
            _ => None,
        }
    }
}

/// 批量操作的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchAction {
    Delete,
    SetVisibility,
    SetCategory,
    SetTags,
}

impl BatchAction {
    pub fn as_str(self) -> &'static str {
        match self {
            BatchAction::Delete => "delete",
            BatchAction::SetVisibility => "set_visibility",
            BatchAction::SetCategory => "set_category",
            BatchAction::SetTags => "set_tags",
        }
    }

    pub fn from_query(value: &str) -> Option<Self> {
        match value {
            "delete" => Some(BatchAction::Delete),
            "set_visibility" => Some(BatchAction::SetVisibility),
            "set_category" => Some(BatchAction::SetCategory),
            "set_tags" => Some(BatchAction::SetTags),
            _ => None,
        }
    }
}

/// 封面异常的提示类型（后台详情接口的 `cover_warning`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverWarning {
    /// `cover_node_id` 有值但节点不存在（被删了）。
    NodeMissing,
    /// 节点存在但对访客不可见（在私有目录下）。
    NodePrivate,
    /// 节点在库但磁盘文件丢了。
    FileMissing,
}

impl CoverWarning {
    pub fn as_str(self) -> &'static str {
        match self {
            CoverWarning::NodeMissing => "node_missing",
            CoverWarning::NodePrivate => "node_private",
            CoverWarning::FileMissing => "file_missing",
        }
    }
}

