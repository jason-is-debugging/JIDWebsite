//! 后台视角的文章读取：列表、可见性计数、相邻文章。
//!
//! 拆出来单独放 —— 后台列表的过滤维度（可见性 / 关键词 / 置顶 / 草稿开关）
//! 与访客列表完全不同，混在一起两边都要加条件分支。

use sqlx::{Row, Sqlite};

use crate::error::AppResult;
use crate::models::blog::{Article, ArticleId, CategoryId};

use super::article_read::{
    AdminArticleListQuery, ArticleNeighbor, VisibilityCounts, ARTICLE_COLUMNS,
};
use super::common::push_tag_filter;
use super::{map_article, SqlxBlogRepository};

impl SqlxBlogRepository {
    /// 后台侧文章列表。
    pub async fn list_admin_articles(
        &self,
        q: &AdminArticleListQuery,
    ) -> AppResult<(Vec<Article>, i64)> {
        let mut builder = sqlx::QueryBuilder::<Sqlite>::new("SELECT ");
        builder.push(ARTICLE_COLUMNS);
        builder.push(" FROM article a WHERE 1 = 1");

        self.push_admin_filters(&mut builder, q);

        builder.push(" ORDER BY ");
        builder.push(q.sort.order_by());
        builder.push(" LIMIT ");
        builder.push_bind(q.page_size);
        builder.push(" OFFSET ");
        builder.push_bind((q.page - 1) * q.page_size);

        let rows = builder.build().fetch_all(&self.pool).await?;
        let items = rows.iter().filter_map(|r| map_article(r).ok()).collect();

        let total = self.count_admin_articles(q).await?;
        Ok((items, total))
    }

    /// 后台侧列表的 `total` 计数。
    pub async fn count_admin_articles(&self, q: &AdminArticleListQuery) -> AppResult<i64> {
        let mut builder =
            sqlx::QueryBuilder::<Sqlite>::new("SELECT COUNT(*) FROM article a WHERE 1 = 1");
        self.push_admin_filters(&mut builder, q);

        let row = builder.build().fetch_one(&self.pool).await?;
        Ok(row.try_get::<i64, _>(0).unwrap_or(0))
    }

    /// 后台侧的公共过滤条件。
    ///
    /// **两个条件叠加**（契约后台 §1.2）：
    /// `(:visibility IS NULL OR a.visibility = :visibility)`
    /// `AND (:include_draft = 1 OR a.visibility <> 'draft')`
    ///
    /// 开关关着 + 筛选器选了草稿 → 空列表。这是有意的：开关是全局闸门。
    fn push_admin_filters(
        &self,
        builder: &mut sqlx::QueryBuilder<'_, Sqlite>,
        q: &AdminArticleListQuery,
    ) {
        if let Some(v) = q.visibility {
            builder.push(" AND a.visibility = ");
            builder.push_bind(v.as_str());
        }

        if !q.include_draft {
            builder.push(" AND a.visibility <> 'draft'");
        }

        if let Some(keyword) = &q.keyword {
            let pattern = super::common::like_pattern(keyword);
            builder.push(" AND (a.title LIKE ");
            builder.push_bind(pattern.clone());
            builder.push(" ESCAPE '\\' OR a.summary LIKE ");
            builder.push_bind(pattern.clone());
            builder.push(" ESCAPE '\\' OR a.content_md LIKE ");
            builder.push_bind(pattern);
            builder.push(" ESCAPE '\\')");
        }

        if let Some(cat) = q.category_id {
            builder.push(" AND a.category_id = ");
            builder.push_bind(cat);
        }

        push_tag_filter(builder, &q.tag_ids, q.tag_mode);

        if let Some(is_top) = q.is_top {
            builder.push(" AND a.is_top = ");
            builder.push_bind(if is_top { 1i64 } else { 0i64 });
        }
    }

    /// 后台列表的可见性角标。**不受其它筛选条件影响**。
    pub async fn visibility_counts(&self) -> AppResult<VisibilityCounts> {
        let row = sqlx::query(
            "SELECT
            COUNT(*) AS all_count,
            COUNT(CASE WHEN visibility = 'public'  THEN 1 END) AS public_count,
            COUNT(CASE WHEN visibility = 'private' THEN 1 END) AS private_count,
            COUNT(CASE WHEN visibility = 'draft'   THEN 1 END) AS draft_count
         FROM article",
        )
        .fetch_one(&self.pool)
        .await?;

        Ok(VisibilityCounts {
            all: row.try_get::<i64, _>("all_count").unwrap_or(0),
            public: row.try_get::<i64, _>("public_count").unwrap_or(0),
            private: row.try_get::<i64, _>("private_count").unwrap_or(0),
            draft: row.try_get::<i64, _>("draft_count").unwrap_or(0),
        })
    }

    /// 上一篇（更早的一篇）。
    ///
    /// ⚠️ **必须用 `(published_at, id)` 的字典序比较** ——
    /// 只写 `published_at < :pa` 的话，同一秒发布的两篇文章会互相看不见。
    ///
    /// `include_private` = `true` 时不限可见性（后台用）。
    pub async fn find_prev_article(
        &self,
        published_at: &str,
        id: ArticleId,
        category_id: Option<CategoryId>,
        include_private: bool,
    ) -> AppResult<Option<ArticleNeighbor>> {
        let mut builder = sqlx::QueryBuilder::<Sqlite>::new(
            "SELECT id, title, slug FROM article WHERE (published_at < ",
        );
        builder.push_bind(published_at.to_string());
        builder.push(" OR (published_at = ");
        builder.push_bind(published_at.to_string());
        builder.push(" AND id < ");
        builder.push_bind(id);
        builder.push("))");

        if !include_private {
            builder.push(" AND visibility = 'public'");
        }
        if let Some(cat) = category_id {
            builder.push(" AND category_id = ");
            builder.push_bind(cat);
        }

        builder.push(" ORDER BY published_at DESC, id DESC LIMIT 1");

        self.fetch_neighbor(&mut builder).await
    }

    /// 下一篇（更新的一篇）。
    pub async fn find_next_article(
        &self,
        published_at: &str,
        id: ArticleId,
        category_id: Option<CategoryId>,
        include_private: bool,
    ) -> AppResult<Option<ArticleNeighbor>> {
        let mut builder = sqlx::QueryBuilder::<Sqlite>::new(
            "SELECT id, title, slug FROM article WHERE (published_at > ",
        );
        builder.push_bind(published_at.to_string());
        builder.push(" OR (published_at = ");
        builder.push_bind(published_at.to_string());
        builder.push(" AND id > ");
        builder.push_bind(id);
        builder.push("))");

        if !include_private {
            builder.push(" AND visibility = 'public'");
        }
        if let Some(cat) = category_id {
            builder.push(" AND category_id = ");
            builder.push_bind(cat);
        }

        builder.push(" ORDER BY published_at ASC, id ASC LIMIT 1");

        self.fetch_neighbor(&mut builder).await
    }

    /// 取相邻文章的一行。
    async fn fetch_neighbor(
        &self,
        builder: &mut sqlx::QueryBuilder<'_, Sqlite>,
    ) -> AppResult<Option<ArticleNeighbor>> {
        let row = builder.build().fetch_optional(&self.pool).await?;

        match row {
            Some(r) => Ok(Some(ArticleNeighbor {
                id: r.try_get("id").unwrap_or(0),
                title: r.try_get("title").unwrap_or_default(),
                slug: r.try_get("slug").unwrap_or_default(),
            })),
            None => Ok(None),
        }
    }
}
