//! 博客业务逻辑。
//!
//! **权限校验全部集中在这里**（项目硬约定）。
//! handler 只做参数解析与响应组装。
//!
//! 两条基线在这里落地：
//!
//! - **不可见资源按"不存在"处理** —— 私有 / 草稿文章对访客一律 404，
//!   不返回 403，不泄露存在性。
//! - **集合查询在数据库层按角色过滤** —— 可见性条件写在 SQL 的 WHERE 里。
//!
//! 按职责拆成几个子模块，每个都不超过 400 行：
//!
//! | 模块 | 职责 |
//! | --- | --- |
//! | [`guest`] | 访客侧读取（列表、详情、分类、标签、相邻文章） |
//! | [`guest_search`] | 访客侧检索（FTS5 与 LIKE 两条路径） |
//! | [`admin_article`] | 后台文章（列表、详情、创建、更新、删除、批量） |
//! | [`admin_article_helpers`] | 后台文章的内部辅助（标签校验、同名警告） |
//! | [`admin_moderation`] | 后台流转（可见性、置顶、阅读量清零） |
//! | [`admin_taxonomy`] | 后台分类（CRUD + 影响预检 + 删除策略） |
//! | [`admin_tag`] | 后台标签（CRUD + 影响预检 + 删除策略） |
//! | [`cover`] | 封面地址解析 |
//! | [`slug`] | slug 生成与冲突处理 |
//! | [`fts`] | FTS5 建表与降级 |
//! | [`view_count`] | 阅读量计数与访客去重 |
//! | [`types`] | 响应结构体 |
//!
//! `*_types` 结尾的模块只放入参与结果类型 —— 它们被 handler 直接构造，
//! 和 service 实现放一起会让两个文件都变长。

use sqlx::SqlitePool;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::models::blog::{Article, Category, Tag};
use crate::repositories::sqlx::SqlxBlogRepository;
use crate::services::media_ref::MediaRefService;

pub mod admin_article;
pub mod admin_article_helpers;
pub mod admin_article_types;
pub mod admin_category_types;
pub mod admin_moderation;
pub mod admin_tag;
pub mod admin_taxonomy;
pub mod cover;
pub mod fts;
pub mod guest;
pub mod guest_search;
pub mod slug;
pub mod types;
pub mod view_count;

pub use types::*;

/// 批量操作的文章数上限。
///
/// **超限明确报错 `40008`，不截断** —— 截断会让管理员以为全删了。
pub const MAX_BATCH_ARTICLES: usize = 100;

/// 博客业务。
#[derive(Clone)]
pub struct BlogService {
    pool: SqlitePool,
    /// FTS5 是否可用。**启动时探测一次**，存全局（数据模型 §5.5.2）。
    fts_available: bool,
    /// 阅读量去重的盐。
    visitor_salt: String,
    /// 可信代理列表。空 = 不采信 `X-Forwarded-For`。
    trusted_proxies: Vec<String>,
    /// 媒体引用服务（文章保存 / 删除时同步）。
    media_ref: MediaRefService,
}

impl BlogService {
    /// 构造服务。
    pub fn new(
        pool: SqlitePool,
        fts_available: bool,
        visitor_salt: String,
        trusted_proxies: Vec<String>,
        media_ref: MediaRefService,
    ) -> Self {
        Self {
            pool,
            fts_available,
            visitor_salt,
            trusted_proxies,
            media_ref,
        }
    }

    /// 媒体引用服务。
    pub fn media_ref(&self) -> &MediaRefService {
        &self.media_ref
    }

    /// 仓储实例。
    pub(crate) fn repo(&self) -> SqlxBlogRepository {
        SqlxBlogRepository::new(self.pool.clone())
    }

    /// 数据库连接池。跨域的读（比如封面节点解析）需要用。
    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    /// FTS5 是否可用。
    pub fn fts_available(&self) -> bool {
        self.fts_available
    }

    /// 搜索模式。响应里的 `search_mode`。
    pub fn search_mode(&self) -> fts::SearchMode {
        if self.fts_available {
            fts::SearchMode::Fts5
        } else {
            fts::SearchMode::Like
        }
    }

    /// 阅读量去重的盐。
    pub(crate) fn visitor_salt(&self) -> &str {
        &self.visitor_salt
    }

    /// 可信代理列表。
    pub(crate) fn trusted_proxies(&self) -> &[String] {
        &self.trusted_proxies
    }

    // ---- 内部辅助 ----

    /// 取文章，不存在返回 404（后台语义）。
    pub(crate) async fn require_article(&self, id: i64) -> AppResult<Article> {
        self.repo()
            .find_article(id)
            .await?
            .ok_or_else(|| AppError::business(ErrorCode::ArticleNotFound))
    }

    /// 取分类，不存在返回 404。
    pub(crate) async fn require_category(&self, id: i64) -> AppResult<Category> {
        self.repo()
            .find_category(id)
            .await?
            .ok_or_else(|| AppError::business(ErrorCode::CategoryNotFound))
    }

    /// 取标签，不存在返回 404。
    pub(crate) async fn require_tag(&self, id: i64) -> AppResult<Tag> {
        self.repo()
            .find_tag(id)
            .await?
            .ok_or_else(|| AppError::business(ErrorCode::TagNotFound))
    }
}

/// 访客侧的"不可见"。
///
/// **私有 / 草稿文章与不存在的文章返回完全一样的错误** ——
/// 不泄露资源存在性（项目基线第 2 条）。
pub(crate) fn article_not_visible() -> AppError {
    AppError::business_with(ErrorCode::ResourceNotVisible, "文章不存在")
}

/// slug 冲突。
pub(crate) fn slug_conflict(label: &str, slug: &str) -> AppError {
    AppError::business_with(
        ErrorCode::SlugConflict,
        format!("别名「{slug}」已被占用，请换一个{label}别名"),
    )
}

/// 分类名冲突。**与 slug 冲突分开报** —— 两件事要分开说。
pub(crate) fn category_name_conflict(name: &str) -> AppError {
    AppError::business_with(
        ErrorCode::CategoryNameConflict,
        format!("已存在同名分类「{name}」"),
    )
}

/// 标签名重复警告。
///
/// **警告不是错误** —— 同名标签是冗余数据，不阻断操作（需求 J-27）。
pub(crate) fn tag_name_warning(name: &str) -> String {
    format!("已存在同名标签「{name}」，标签云里可能出现重复项")
}

/// 乐观并发冲突。
///
/// **必须用 `40005` 而不是 `10003`** —— 前端会把 `10003` 当普通表单校验失败处理，
/// 直接丢掉稿子。并发冲突需要专门的前端行为（弹冲突框、保留本地内容）。
///
/// ⚠️ 版本号必须走**结构化字段**（`errors[].expected_revision` /
///    `errors[].current_revision`），不能只塞进 message 文本 ——
///    前端要拿 `current_revision` 实现「用我的覆盖」（带上最新版本号重发 PUT），
///    从中文文案里解析数字不可靠，文案一改就崩。
pub(crate) fn content_modified(expected: i64, current: i64) -> AppError {
    AppError::business_with_fields(
        ErrorCode::ContentModified,
        format!("文章已被修改（你的版本 {expected}，当前版本 {current}），请刷新后重试"),
        vec![crate::error::FieldError {
            field: "revision".to_string(),
            message: "文章已被修改，请刷新后重试".to_string(),
            expected_revision: Some(expected),
            current_revision: Some(current),
        }],
    )
}

/// 批量操作超限。
pub(crate) fn batch_too_large(actual: usize) -> AppError {
    AppError::business_with(
        ErrorCode::BatchTooLarge,
        format!("一次最多处理 {MAX_BATCH_ARTICLES} 篇文章，本次收到 {actual} 篇"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn article_not_visible_uses_404_semantics() {
        // 不可见资源按"不存在"处理 —— 不返回 403
        let err = article_not_visible();
        assert_eq!(err.code(), ErrorCode::ResourceNotVisible);
        assert_eq!(err.code().status(), axum::http::StatusCode::NOT_FOUND);
    }

    #[test]
    fn content_modified_is_not_validation_failed() {
        // 前端会区别对待这两个码 —— 复用 10003 会丢稿
        let err = content_modified(7, 9);
        assert_eq!(err.code(), ErrorCode::ContentModified);
        assert_ne!(err.code(), ErrorCode::ValidationFailed);
        assert_eq!(err.code().status(), axum::http::StatusCode::CONFLICT);
    }

    #[test]
    fn content_modified_message_carries_both_versions() {
        let msg = content_modified(7, 9).public_message();
        assert!(msg.contains('7'), "文案应当包含客户端版本：{msg}");
        assert!(msg.contains('9'), "文案应当包含当前版本：{msg}");
    }

    #[test]
    fn slug_and_name_conflicts_use_different_codes() {
        let slug_err = slug_conflict("文章", "tech");
        let name_err = category_name_conflict("技术");

        assert_eq!(slug_err.code(), ErrorCode::SlugConflict);
        assert_eq!(name_err.code(), ErrorCode::CategoryNameConflict);
        assert_ne!(slug_err.public_message(), name_err.public_message());
    }

    #[test]
    fn batch_too_large_reports_actual_count() {
        let err = batch_too_large(150);
        assert_eq!(err.code(), ErrorCode::BatchTooLarge);
        assert!(err.public_message().contains("150"));
    }
}
