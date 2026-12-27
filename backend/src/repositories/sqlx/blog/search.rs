//! 全文检索：FTS5 模式与 LIKE 降级模式。
//!
//! 拆出来单独放 —— 检索的 SQL 构造比列表查询复杂得多，
//! 混在一起会把 `article_read` 撑到 700 行。

use sqlx::{Row, Sqlite};

use crate::error::AppResult;
use crate::models::blog::Article;

use super::article_read::{SearchQuery, ARTICLE_COLUMNS};
use super::common::push_tag_filter;
use super::{map_article, SqlxBlogRepository};

impl SqlxBlogRepository {
    /// FTS5 模式的检索。
    ///
    /// 外部内容表模式 —— 必须 JOIN 回 `article` 表才能取到列值。
    /// `visibility = 'public'` 的过滤在 JOIN 之后。
    pub async fn search_fts(
        &self,
        q: &SearchQuery,
        fts_query: &str,
    ) -> AppResult<(Vec<Article>, i64)> {
        let mut builder = sqlx::QueryBuilder::<Sqlite>::new("SELECT ");
        builder.push(ARTICLE_COLUMNS);
        builder.push(" FROM article_fts f JOIN article a ON a.id = f.rowid");
        builder.push(" WHERE article_fts MATCH ");
        builder.push_bind(fts_query.to_string());
        builder.push(" AND a.visibility = 'public'");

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

        let total = self.count_search_fts(fts_query, q).await?;
        Ok((items, total))
    }

    /// FTS5 模式的命中总数。
    async fn count_search_fts(&self, fts_query: &str, q: &SearchQuery) -> AppResult<i64> {
        let mut builder = sqlx::QueryBuilder::<Sqlite>::new(
            "SELECT COUNT(*) FROM article_fts f JOIN article a ON a.id = f.rowid",
        );
        builder.push(" WHERE article_fts MATCH ");
        builder.push_bind(fts_query.to_string());
        builder.push(" AND a.visibility = 'public'");

        if let Some(slug) = &q.category_slug {
            builder.push(" AND a.category_id = (SELECT id FROM category WHERE slug = ");
            builder.push_bind(slug.clone());
            builder.push(")");
        }

        push_tag_filter(&mut builder, &q.tag_ids, q.tag_mode);

        let row = builder.build().fetch_one(&self.pool).await?;
        Ok(row.try_get::<i64, _>(0).unwrap_or(0))
    }

    /// LIKE 模式的检索（降级路径）。
    ///
    /// **多关键词 → 多个 AND 条件** —— 每个关键词都要在某处命中，
    /// 与 FTS5 的 AND 语义一致。
    pub async fn search_like(
        &self,
        q: &SearchQuery,
        keywords: &[String],
    ) -> AppResult<(Vec<Article>, i64)> {
        let mut builder = sqlx::QueryBuilder::<Sqlite>::new("SELECT ");
        builder.push(ARTICLE_COLUMNS);
        builder.push(" FROM article a WHERE a.visibility = 'public'");

        for keyword in keywords {
            let pattern = super::common::like_pattern(keyword);
            builder.push(" AND (a.title LIKE ");
            builder.push_bind(pattern.clone());
            builder.push(" ESCAPE '\\' OR a.summary LIKE ");
            builder.push_bind(pattern.clone());
            builder.push(" ESCAPE '\\' OR a.content_md LIKE ");
            builder.push_bind(pattern);
            builder.push(" ESCAPE '\\')");
        }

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

        let total = self.count_search_like(keywords, q).await?;
        Ok((items, total))
    }

    /// LIKE 模式的命中总数。
    async fn count_search_like(&self, keywords: &[String], q: &SearchQuery) -> AppResult<i64> {
        let mut builder = sqlx::QueryBuilder::<Sqlite>::new(
            "SELECT COUNT(*) FROM article a WHERE a.visibility = 'public'",
        );

        for keyword in keywords {
            let pattern = super::common::like_pattern(keyword);
            builder.push(" AND (a.title LIKE ");
            builder.push_bind(pattern.clone());
            builder.push(" ESCAPE '\\' OR a.summary LIKE ");
            builder.push_bind(pattern.clone());
            builder.push(" ESCAPE '\\' OR a.content_md LIKE ");
            builder.push_bind(pattern);
            builder.push(" ESCAPE '\\')");
        }

        if let Some(slug) = &q.category_slug {
            builder.push(" AND a.category_id = (SELECT id FROM category WHERE slug = ");
            builder.push_bind(slug.clone());
            builder.push(")");
        }

        push_tag_filter(&mut builder, &q.tag_ids, q.tag_mode);

        let row = builder.build().fetch_one(&self.pool).await?;
        Ok(row.try_get::<i64, _>(0).unwrap_or(0))
    }
}
