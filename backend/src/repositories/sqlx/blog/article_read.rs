//! 文章读取：列表、详情、计数、相邻文章。
//!
//! **可见性过滤在 SQL 的 WHERE 里** —— 访客侧一律 `a.visibility = 'public'`，
//! 后台侧按草稿开关与筛选器拼条件。

use sqlx::{Row, Sqlite};

use crate::error::AppResult;
use crate::models::blog::{
    AdminArticleSort, Article, ArticleId, ArticleSort, CategoryId, TagId, TagMatchMode, Visibility,
};

use super::common::{push_tag_filter, split_keywords};
use super::{map_article, SqlxBlogRepository};

/// 文章列表的公共列。
pub(super) const ARTICLE_COLUMNS: &str = "a.id, a.title, a.slug, a.summary, a.content_md, \
     a.cover_node_id, a.cover_url, a.category_id, a.visibility, a.is_top, a.view_count, \
     a.published_at, a.source, a.revision, a.created_at, a.updated_at";

/// 访客侧文章列表的查询条件。
#[derive(Debug, Clone)]
pub struct ArticleListQuery {
    pub page: i64,
    pub page_size: i64,
    /// 分类 slug。`None` = 不筛。slug 不存在 → 返回空列表，不报错。
    pub category_slug: Option<String>,
    /// 标签 ID 列表。空 = 不筛。
    pub tag_ids: Vec<TagId>,
    pub tag_mode: TagMatchMode,
    pub sort: ArticleSort,
}

/// 后台侧文章列表的查询条件。
#[derive(Debug, Clone)]
pub struct AdminArticleListQuery {
    pub page: i64,
    pub page_size: i64,
    /// 草稿开关。`false` 时草稿不进结果集。
    pub include_draft: bool,
    /// 可见性筛选。`None` = 三种都查（受草稿开关约束）。
    pub visibility: Option<Visibility>,
    /// 关键词。匹配标题 / 摘要 / 正文。`None` = 不筛。
    pub keyword: Option<String>,
    pub category_id: Option<CategoryId>,
    pub tag_ids: Vec<TagId>,
    pub tag_mode: TagMatchMode,
    pub sort: AdminArticleSort,
    /// 置顶筛选。`None` = 不筛。
    pub is_top: Option<bool>,
}

/// 检索的查询条件。
#[derive(Debug, Clone)]
pub struct SearchQuery {
    pub keyword: String,
    pub page: i64,
    pub page_size: i64,
    pub category_slug: Option<String>,
    pub tag_ids: Vec<TagId>,
    pub tag_mode: TagMatchMode,
    pub sort: ArticleSort,
}

/// 后台列表的可见性角标。
///
/// **不受其它筛选条件影响** —— 角标的作用是"每个档位里各有多少篇"，
/// 让管理员选筛选器。如果角标也跟着关键词筛，"公开 0"会让他以为是空的。
#[derive(Debug, Clone, Copy, Default)]
pub struct VisibilityCounts {
    pub all: i64,
    pub public: i64,
    pub private: i64,
    pub draft: i64,
}

/// 文章的相邻摘要。
#[derive(Debug, Clone)]
pub struct ArticleNeighbor {
    pub id: ArticleId,
    pub title: String,
    pub slug: String,
}

impl SqlxBlogRepository {
    /// 访客侧文章列表。
    pub async fn list_public_articles(
        &self,
        q: &ArticleListQuery,
    ) -> AppResult<(Vec<Article>, i64)> {
        let mut builder = sqlx::QueryBuilder::<Sqlite>::new("SELECT ");
        builder.push(ARTICLE_COLUMNS);
        builder.push(" FROM article a");

        // 可见性过滤 —— 永远存在，无条件（契约访客侧 §3.1.2）。
        builder.push(" WHERE a.visibility = 'public'");

        // 分类筛选（按 slug）。
        if let Some(slug) = &q.category_slug {
            builder.push(" AND a.category_id = (SELECT id FROM category WHERE slug = ");
            builder.push_bind(slug.clone());
            builder.push(")");
        }

        push_tag_filter(&mut builder, &q.tag_ids, q.tag_mode);

        builder.push(" ORDER BY ");
        builder.push(q.sort.order_by());
        builder.push(" LIMIT ");
        builder.push_bind(q.page_size);
        builder.push(" OFFSET ");
        builder.push_bind((q.page - 1) * q.page_size);

        let rows = builder.build().fetch_all(&self.pool).await?;
        let items = rows.iter().filter_map(|r| map_article(r).ok()).collect();

        let total = self.count_public_articles(q).await?;
        Ok((items, total))
    }

    /// 访客侧列表的 `total` 计数。
    ///
    /// **与列表查询用同一套 WHERE 条件** —— 只去掉 ORDER BY / LIMIT / OFFSET。
    /// 不要用同一个 SQL 查两遍（两次查询之间数据可能变）。
    pub async fn count_public_articles(&self, q: &ArticleListQuery) -> AppResult<i64> {
        let mut builder = sqlx::QueryBuilder::<Sqlite>::new("SELECT COUNT(*) FROM article a");
        builder.push(" WHERE a.visibility = 'public'");

        if let Some(slug) = &q.category_slug {
            builder.push(" AND a.category_id = (SELECT id FROM category WHERE slug = ");
            builder.push_bind(slug.clone());
            builder.push(")");
        }

        push_tag_filter(&mut builder, &q.tag_ids, q.tag_mode);

        let row = builder.build().fetch_one(&self.pool).await?;
        Ok(row.try_get::<i64, _>(0).unwrap_or(0))
    }

    /// 按 ID 取文章。**不做可见性过滤** —— 由调用方决定口径。
    pub async fn find_article(&self, id: ArticleId) -> AppResult<Option<Article>> {
        let sql = format!("SELECT {ARTICLE_COLUMNS} FROM article a WHERE a.id = ?");
        let row = sqlx::query(&sql)
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;

        match row {
            Some(r) => Ok(Some(map_article(&r)?)),
            None => Ok(None),
        }
    }

    /// 按 slug 取文章。
    pub async fn find_article_by_slug(&self, slug: &str) -> AppResult<Option<Article>> {
        let sql = format!("SELECT {ARTICLE_COLUMNS} FROM article a WHERE a.slug = ?");
        let row = sqlx::query(&sql)
            .bind(slug)
            .fetch_optional(&self.pool)
            .await?;

        match row {
            Some(r) => Ok(Some(map_article(&r)?)),
            None => Ok(None),
        }
    }

    /// 取一篇**对访客可见**的文章。
    ///
    /// 可见性在 SQL 层过滤 —— 不存在与不可见都返回 `None`，
    /// service 层据此统一报 404（不泄露存在性）。
    pub async fn find_public_article_by_id(&self, id: ArticleId) -> AppResult<Option<Article>> {
        let sql = format!(
            "SELECT {ARTICLE_COLUMNS} FROM article a WHERE a.id = ? AND a.visibility = 'public'"
        );
        let row = sqlx::query(&sql)
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;

        match row {
            Some(r) => Ok(Some(map_article(&r)?)),
            None => Ok(None),
        }
    }

    /// 取一篇**对访客可见**的文章（按 slug）。
    pub async fn find_public_article_by_slug(&self, slug: &str) -> AppResult<Option<Article>> {
        let sql = format!(
            "SELECT {ARTICLE_COLUMNS} FROM article a WHERE a.slug = ? AND a.visibility = 'public'"
        );
        let row = sqlx::query(&sql)
            .bind(slug)
            .fetch_optional(&self.pool)
            .await?;

        match row {
            Some(r) => Ok(Some(map_article(&r)?)),
            None => Ok(None),
        }
    }

    /// 分类 ID 列表对应的文章数（公开 / 全部）。
    ///
    /// 用 `COUNT(a.id)` 不用 `COUNT(*)` —— LEFT JOIN 下 `COUNT(*)` 会把
    /// 无文章的分类算成 1。
    pub async fn counts_by_category(
        &self,
        category_ids: &[CategoryId],
    ) -> AppResult<std::collections::HashMap<CategoryId, (i64, i64)>> {
        if category_ids.is_empty() {
            return Ok(Default::default());
        }

        let mut builder = sqlx::QueryBuilder::<Sqlite>::new(
            "SELECT category_id,
                    COUNT(CASE WHEN visibility = 'public' THEN 1 END) AS public_count,
                    COUNT(id) AS all_count
             FROM article WHERE category_id IN (",
        );
        let mut separated = builder.separated(", ");
        for id in category_ids {
            separated.push_bind(id);
        }
        builder.push(") GROUP BY category_id");

        let rows = builder.build().fetch_all(&self.pool).await?;

        let mut out = std::collections::HashMap::new();
        for r in rows {
            let id = r.try_get::<i64, _>("category_id").unwrap_or(0);
            out.insert(
                id,
                (
                    r.try_get::<i64, _>("public_count").unwrap_or(0),
                    r.try_get::<i64, _>("all_count").unwrap_or(0),
                ),
            );
        }
        Ok(out)
    }

    /// 标签 ID 列表对应的文章数（公开 / 全部）。
    pub async fn counts_by_tag(
        &self,
        tag_ids: &[TagId],
    ) -> AppResult<std::collections::HashMap<TagId, (i64, i64)>> {
        if tag_ids.is_empty() {
            return Ok(Default::default());
        }

        let mut builder = sqlx::QueryBuilder::<Sqlite>::new(
            "SELECT at.tag_id,
                    COUNT(CASE WHEN a.visibility = 'public' THEN 1 END) AS public_count,
                    COUNT(a.id) AS all_count
             FROM article_tag at JOIN article a ON a.id = at.post_id
             WHERE at.tag_id IN (",
        );
        let mut separated = builder.separated(", ");
        for id in tag_ids {
            separated.push_bind(id);
        }
        builder.push(") GROUP BY at.tag_id");

        let rows = builder.build().fetch_all(&self.pool).await?;

        let mut out = std::collections::HashMap::new();
        for r in rows {
            let id = r.try_get::<i64, _>("tag_id").unwrap_or(0);
            out.insert(
                id,
                (
                    r.try_get::<i64, _>("public_count").unwrap_or(0),
                    r.try_get::<i64, _>("all_count").unwrap_or(0),
                ),
            );
        }
        Ok(out)
    }

    /// 某分类下的文章（用于分类删除的影响预检）。
    pub async fn list_articles_in_category(
        &self,
        category_id: CategoryId,
        limit: i64,
    ) -> AppResult<Vec<(ArticleId, String, Visibility)>> {
        let rows = sqlx::query(
            "SELECT id, title, visibility FROM article
             WHERE category_id = ?
             ORDER BY COALESCE(published_at, '') DESC, id DESC
             LIMIT ?",
        )
        .bind(category_id)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .iter()
            .filter_map(|r| {
                Some((
                    r.try_get("id").ok()?,
                    r.try_get("title").unwrap_or_default(),
                    Visibility::from_str_lossy(
                        &r.try_get::<String, _>("visibility").unwrap_or_default(),
                    ),
                ))
            })
            .collect())
    }

    /// 某标签下的文章（用于标签删除的影响预检）。
    pub async fn list_articles_in_tag(
        &self,
        tag_id: TagId,
        limit: i64,
    ) -> AppResult<Vec<(ArticleId, String, Visibility)>> {
        let rows = sqlx::query(
            "SELECT a.id, a.title, a.visibility FROM article a
             JOIN article_tag at ON at.post_id = a.id
             WHERE at.tag_id = ?
             ORDER BY COALESCE(a.published_at, '') DESC, a.id DESC
             LIMIT ?",
        )
        .bind(tag_id)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .iter()
            .filter_map(|r| {
                Some((
                    r.try_get("id").ok()?,
                    r.try_get("title").unwrap_or_default(),
                    Visibility::from_str_lossy(
                        &r.try_get::<String, _>("visibility").unwrap_or_default(),
                    ),
                ))
            })
            .collect())
    }

    /// 分类下的文章数（公开 / 全部）。
    pub async fn count_articles_in_category(
        &self,
        category_id: CategoryId,
    ) -> AppResult<(i64, i64)> {
        let row = sqlx::query(
            "SELECT COUNT(CASE WHEN visibility = 'public' THEN 1 END) AS public_count,
                    COUNT(id) AS all_count
             FROM article WHERE category_id = ?",
        )
        .bind(category_id)
        .fetch_one(&self.pool)
        .await?;

        Ok((
            row.try_get::<i64, _>("public_count").unwrap_or(0),
            row.try_get::<i64, _>("all_count").unwrap_or(0),
        ))
    }

    /// 标签下的文章数（公开 / 全部）。
    pub async fn count_articles_in_tag(&self, tag_id: TagId) -> AppResult<(i64, i64)> {
        let row = sqlx::query(
            "SELECT COUNT(CASE WHEN a.visibility = 'public' THEN 1 END) AS public_count,
                    COUNT(a.id) AS all_count
             FROM article_tag at JOIN article a ON a.id = at.post_id
             WHERE at.tag_id = ?",
        )
        .bind(tag_id)
        .fetch_one(&self.pool)
        .await?;

        Ok((
            row.try_get::<i64, _>("public_count").unwrap_or(0),
            row.try_get::<i64, _>("all_count").unwrap_or(0),
        ))
    }

    /// 关键词拆分（供 service 层构造查询串）。
    pub fn split_keywords(keyword: &str) -> Vec<String> {
        split_keywords(keyword)
    }
}
