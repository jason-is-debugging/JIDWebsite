//! 博客接口的响应结构体。
//!
//! 拆出来单独放 —— 这些类型被 handler 大量引用，
//! 混在业务逻辑里会让 service 模块涨到近千行。

use serde::{Deserialize, Serialize};

use crate::models::blog::{
    ArticleId, ArticleSort, AdminArticleSort, CategoryId, CoverWarning, TagColor, TagId,
    Visibility,
};

/// 分页信息。
///
/// ⚠️ **阶段三的列表响应不用这个嵌套结构** —— 直接把三个字段平铺到响应里
///    （见下方 `ArticleListResponse` 等）。
///
///    阶段一契约 §1.4 已经定义了「分页响应统一结构」是**平铺**的
///    `{items, total, page, page_size}`，阶段二也一直用它。
///    阶段三初版另起了一套嵌套的 `pagination` —— 等于同一站点两种分页口径，
///    前端得为博客单独写一套适配。已改回平铺口径。
///
/// 这个类型保留下来是因为 `total_pages` 在别处要用（前端自己算也行，
/// 但后端也算了一份，删了要改更多地方）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageInfo {
    pub page: i64,
    pub page_size: i64,
    pub total: i64,
    pub total_pages: i64,
}

impl PageInfo {
    pub fn new(page: i64, page_size: i64, total: i64) -> Self {
        // 总页数向上取整。`total = 0` → 0 页，不是 1 页。
        let size = page_size.max(1);
        let total_pages = if total <= 0 {
            0
        } else {
            (total + size - 1) / size
        };
        Self {
            page,
            page_size,
            total,
            total_pages,
        }
    }
}

/// 分类引用 —— 文章上挂的分类。
///
/// **为什么用嵌套对象而不是三个平铺字段**（契约 §2.3）：
/// 平铺的话每个响应体里都要带 `category_id` / `category_name` / `category_slug`
/// 三个字段，而「无分类」时这三个都得是 null —— 表达力一样但噪音大。
/// 嵌套后「无分类」就是一个 `category: null`。
///
/// ⚠️ **请求参数仍然用平铺的 `category_id`** —— 那不是同一个东西，
///    那是「要挂到哪个分类」的输入，不是「当前挂着哪个分类」的输出。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryRef {
    pub id: CategoryId,
    pub name: String,
    pub slug: String,
}

/// 文章摘要（列表里的条目）。
///
/// **不含 `content_md`** —— 列表页不需要正文。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArticleBrief {
    pub id: ArticleId,
    pub title: String,
    pub slug: String,
    pub summary: String,
    /// **接口层算出来的**最终封面地址。节点不可见 / 丢失时为 `null`。
    pub cover_url: Option<String>,
    /// 封面节点 ID。**节点挂了也保留原值**（不自动清空）。
    pub cover_node_id: Option<i64>,
    /// 所属分类。无分类时为 `null`。
    pub category: Option<CategoryRef>,
    pub tags: Vec<TagBrief>,
    pub visibility: Visibility,
    pub is_top: bool,
    pub view_count: i64,
    pub published_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

/// 文章详情。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArticleDetail {
    pub id: ArticleId,
    pub title: String,
    pub slug: String,
    pub summary: String,
    pub content_md: String,
    pub cover_url: Option<String>,
    pub cover_node_id: Option<i64>,
    /// 存储层的外部地址（管理员手填的）。与 `cover_url` 是两回事。
    pub cover_external_url: Option<String>,
    /// 所属分类。无分类时为 `null`。
    pub category: Option<CategoryRef>,
    pub tags: Vec<TagBrief>,
    pub visibility: Visibility,
    pub is_top: bool,
    pub view_count: i64,
    /// 正文纯文本字数。
    pub word_count: usize,
    /// 预计阅读分钟。最小值 1。
    pub reading_minutes: i64,
    /// 乐观并发版本号。客户端提交更新时必须带上。
    pub revision: i64,
    pub published_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    /// 上一篇（按发布时间相邻）。契约 B-47。
    ///
    /// **放在详情响应里是为了少一次往返** —— 独立�� `/neighbors` 接口仍保留。
    pub prev: Option<ArticleNeighborBrief>,
    /// 下一篇（按发布时间相邻）。契约 B-47。
    pub next: Option<ArticleNeighborBrief>,
}

/// 后台侧文章详情。含封面异常提示。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminArticleDetail {
    #[serde(flatten)]
    pub article: ArticleDetail,
    /// 封面异常提示。正常时为 `null`。
    pub cover_warning: Option<CoverWarning>,
}

/// 标签摘要。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagBrief {
    pub id: TagId,
    pub name: String,
    pub slug: String,
    pub color: TagColor,
    /// 公开文章数。访客侧下发。
    pub article_count: i64,
    /// 全部文章数。后台专用。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub article_count_all: Option<i64>,
}

/// 分类摘要。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryBrief {
    pub id: CategoryId,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub sort_order: i32,
    pub cover_url: Option<String>,
    pub cover_node_id: Option<i64>,
    /// 公开文章数。访客侧下发。
    pub article_count: i64,
    /// 全部文章数。后台专用。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub article_count_all: Option<i64>,
}

/// 后台分类详情。含封面异常提示与可迁移目标。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminCategoryDetail {
    #[serde(flatten)]
    pub category: CategoryBrief,
    pub cover_warning: Option<CoverWarning>,
}

/// 访客侧文章列表。
///
/// **分页字段平铺**（阶段一契约 §1.4 的统一结构）：
/// `{items, total, page, page_size}`。不嵌套 `pagination`。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArticleListResponse {
    pub items: Vec<ArticleBrief>,
    /// **数据库层过滤后**的总数，不是过滤前的。
    pub total: i64,
    /// 当前页码，从 1 开始。
    pub page: i64,
    /// 每页条数。
    pub page_size: i64,
}

/// 访客侧分类列表。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryListResponse {
    pub items: Vec<CategoryBrief>,
    pub total: i64,
}

/// 访客侧标签云。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagCloudResponse {
    pub items: Vec<TagBrief>,
    /// 有公开文章的标签总数。与 `items` 同口径。
    pub total: i64,
}

/// 检索结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResponse {
    pub items: Vec<ArticleBrief>,
    /// 分页字段平铺（阶段一契约 §1.4）。
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
    /// `fts5` 或 `like`。前端据此提示"当前为模糊匹配模式"。
    pub search_mode: String,
    /// 关键词回显。
    pub keyword: String,
}

/// 相邻文章。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeighborArticles {
    pub prev: Option<ArticleNeighborBrief>,
    pub next: Option<ArticleNeighborBrief>,
}

/// 相邻文章摘要。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArticleNeighborBrief {
    pub id: ArticleId,
    pub title: String,
    pub slug: String,
}

/// 后台文章列表。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminArticleListResponse {
    pub items: Vec<ArticleBrief>,
    /// 分页字段平铺（阶段一契约 §1.4）。
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
    /// 可见性角标。**不受筛选条件影响**。
    pub counts: VisibilityCountPayload,
}

/// 可见性角标。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisibilityCountPayload {
    pub all: i64,
    pub public: i64,
    pub private: i64,
    pub draft: i64,
}

/// 后台分类列表。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminCategoryListResponse {
    pub items: Vec<CategoryBrief>,
    pub total: i64,
}

/// 后台标签列表。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminTagListResponse {
    pub items: Vec<TagBrief>,
    pub total: i64,
}

/// 操作结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationResult {
    pub success: bool,
    /// 受影响的文章数。
    pub affected: i64,
    /// 补充说明。
    pub message: Option<String>,
}

/// 批量操作结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchResult {
    pub success: bool,
    /// 实际处理的文章数。
    pub affected: i64,
    /// 请求里的文章总数。
    pub requested: i64,
    /// 不存在的文章 ID。
    pub missing_ids: Vec<ArticleId>,
}

/// 删除分类的影响预检结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryDeletePreview {
    pub category: CategoryBrief,
    /// 会被影响到的文章数。
    pub affected_articles: i64,
    /// 受影响的文章摘要。
    pub articles: Vec<AffectedArticle>,
    /// 可用的处理策略。
    pub strategies: Vec<DeleteStrategyOption>,
    /// 是否存在其它分类（决定 `migrate` 是否可用）。
    pub has_other_categories: bool,
    /// 可迁移的目标分类。
    pub migrate_targets: Vec<CategoryBrief>,
}

/// 删除标签的影响预检结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagDeletePreview {
    pub tag: TagBrief,
    pub affected_articles: i64,
    pub articles: Vec<AffectedArticle>,
    pub strategies: Vec<DeleteStrategyOption>,
}

/// 可用的删除策略。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteStrategyOption {
    /// 策略标识。`migrate` / `uncategorize` / `delete_articles` / `unbind`。
    pub value: String,
    /// 中文说明。
    pub label: String,
}

/// 受影响的文章摘要。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AffectedArticle {
    pub id: ArticleId,
    pub title: String,
    pub visibility: Visibility,
}

/// 分类删除结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryDeleteResult {
    pub success: bool,
    /// 被删除的分类 ID。
    pub category_id: CategoryId,
    /// 处理的文章数（迁移 / 置空 / 删除，取决于策略）。
    pub affected_articles: i64,
    /// 实际被删除的文章数（只有 `delete_articles` 策略非零）。
    pub deleted_articles: i64,
    /// 采用的策略。
    pub strategy: String,
}

/// 标签删除结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagDeleteResult {
    pub success: bool,
    pub tag_id: TagId,
    /// 被解绑的文章数。
    pub unbound_articles: i64,
    /// 实际被删除的文章数（只有 `delete_articles` 策略非零）。
    pub deleted_articles: i64,
    pub strategy: String,
}

/// 可见性流转结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisibilityChangeResult {
    pub success: bool,
    pub id: ArticleId,
    pub visibility: Visibility,
    /// 是否写了发布时间。
    pub published_at_set: bool,
    /// 当前发布时间。
    pub published_at: Option<chrono::DateTime<chrono::Utc>>,
    /// 新的版本号。
    pub revision: i64,
}

/// 置顶结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopChangeResult {
    pub success: bool,
    pub id: ArticleId,
    pub is_top: bool,
    pub revision: i64,
}

/// 阅读量清零结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewResetResult {
    pub success: bool,
    /// 被清零的文章数。
    pub affected: i64,
    /// 清零前的累计阅读量。
    pub previous_total: i64,
}

/// 单篇阅读量清零结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SingleViewResetResult {
    pub success: bool,
    pub id: ArticleId,
    /// 清零前的阅读量。
    pub previous_count: i64,
}

/// 访客侧排序的字符串形式。
pub fn guest_sort_name(sort: ArticleSort) -> String {
    sort.as_str().to_string()
}

/// 后台排序的字符串形式。
pub fn admin_sort_name(sort: AdminArticleSort) -> String {
    sort.as_str().to_string()
}
