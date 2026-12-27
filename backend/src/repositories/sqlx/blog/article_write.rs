//! 文章写入：创建、更新、可见性流转、置顶、阅读量清零。
//!
//! ⚠️ **乐观并发的核心**：更新走一条 `UPDATE ... WHERE id = ? AND revision = ?`，
//! 把版本检查与写入**原子化**。先 SELECT 再 UPDATE 有竞态窗口 ——
//! 两个请求都 SELECT 到 `revision = 7`，然后都执行 UPDATE，后写的赢。
//! 这就是静默丢稿。

use chrono::{DateTime, Utc};
use sqlx::{Row, Sqlite};

use crate::error::AppResult;
use crate::models::blog::{Article, ArticleId, ArticleSource, Visibility};

use super::{is_unique_violation, SqlxBlogRepository};

/// 新建文章的入参。
#[derive(Debug, Clone)]
pub struct NewArticle {
    pub title: String,
    pub slug: String,
    pub summary: String,
    pub content_md: String,
    pub cover_node_id: Option<i64>,
    /// 存储层的 `cover_url`：管理员手填的外部地址。
    pub cover_url: Option<String>,
    pub category_id: Option<i64>,
    pub visibility: Visibility,
    pub is_top: bool,
    pub source: ArticleSource,
    pub published_at: Option<DateTime<Utc>>,
}

/// 更新文章的入参。**每个字段都是"要改成什么"**。
///
/// 三态语义在 service 层已经解析好了 —— 这里拿到的就是最终值。
#[derive(Debug, Clone)]
pub struct UpdateArticle {
    pub title: String,
    pub slug: String,
    pub summary: String,
    pub content_md: String,
    pub cover_node_id: Option<i64>,
    pub cover_url: Option<String>,
    pub category_id: Option<i64>,
    pub visibility: Visibility,
    pub is_top: bool,
    pub published_at: Option<DateTime<Utc>>,
}

/// 乐观并发冲突。带两个版本号，供 service 层组装错误体。
#[derive(Debug, Clone, Copy)]
pub struct RevisionConflict {
    pub expected: i64,
    pub current: i64,
}

impl SqlxBlogRepository {
    /// 新建文章。返回新文章的 ID。
    ///
    /// `revision` 初始值 = 1（新文章已经有 1 个版本）。
    pub async fn insert_article(&self, new: &NewArticle) -> AppResult<ArticleId> {
        let now = crate::db::time::format_timestamp(Utc::now());
        let published_at = new.published_at.map(crate::db::time::format_timestamp);

        let row = sqlx::query(
            "INSERT INTO article
             (title, slug, summary, content_md, cover_node_id, cover_url, category_id,
              visibility, is_top, view_count, published_at, source, revision, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?, 1, ?, ?)
             RETURNING id",
        )
        .bind(&new.title)
        .bind(&new.slug)
        .bind(&new.summary)
        .bind(&new.content_md)
        .bind(new.cover_node_id)
        .bind(&new.cover_url)
        .bind(new.category_id)
        .bind(new.visibility.as_str())
        .bind(if new.is_top { 1i64 } else { 0i64 })
        .bind(&published_at)
        .bind(new.source.as_str())
        .bind(&now)
        .bind(&now)
        .fetch_one(&self.pool)
        .await?;

        Ok(row.try_get::<i64, _>("id")?)
    }

    /// 更新文章（乐观并发）。
    ///
    /// **一条 UPDATE 完成版本检查与写入** —— 受影响行数为 0 说明版本不匹配。
    pub async fn update_article(
        &self,
        id: ArticleId,
        expected_revision: i64,
        update: &UpdateArticle,
    ) -> AppResult<Result<Article, RevisionConflict>> {
        let now = crate::db::time::format_timestamp(Utc::now());
        let published_at = update.published_at.map(crate::db::time::format_timestamp);

        let result = sqlx::query(
            "UPDATE article SET
                title = ?, slug = ?, summary = ?, content_md = ?,
                cover_node_id = ?, cover_url = ?, category_id = ?,
                visibility = ?, is_top = ?, published_at = ?,
                updated_at = ?, revision = revision + 1
             WHERE id = ? AND revision = ?",
        )
        .bind(&update.title)
        .bind(&update.slug)
        .bind(&update.summary)
        .bind(&update.content_md)
        .bind(update.cover_node_id)
        .bind(&update.cover_url)
        .bind(update.category_id)
        .bind(update.visibility.as_str())
        .bind(if update.is_top { 1i64 } else { 0i64 })
        .bind(&published_at)
        .bind(&now)
        .bind(id)
        .bind(expected_revision)
        .execute(&self.pool)
        .await;

        match result {
            Ok(res) if res.rows_affected() == 1 => {
                let article = self.find_article(id).await?.ok_or_else(|| {
                    crate::error::AppError::Internal("更新后文章消失".to_string())
                })?;
                Ok(Ok(article))
            }
            Ok(_) => {
                // 版本不匹配 —— 查出当前的版本号给前端。
                let current = self.current_revision(id).await?.unwrap_or(0);
                Ok(Err(RevisionConflict {
                    expected: expected_revision,
                    current,
                }))
            }
            Err(e) if is_unique_violation(&e) => {
                // slug 撞了 —— 由 service 层翻译成 40002 并带上冲突实体名。
                Err(crate::error::AppError::business(
                    crate::error::ErrorCode::SlugConflict,
                ))
            }
            Err(e) => Err(e.into()),
        }
    }

    /// 保存推送时的原始文件文本（P-07）。
    pub async fn set_original_md(&self, id: ArticleId, original_md: Option<&str>) -> AppResult<()> {
        sqlx::query("UPDATE article SET original_md = ? WHERE id = ?")
            .bind(original_md)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// 取当前版本号。
    pub async fn current_revision(&self, id: ArticleId) -> AppResult<Option<i64>> {
        let row = sqlx::query("SELECT revision FROM article WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;

        match row {
            Some(r) => Ok(Some(r.try_get::<i64, _>("revision").unwrap_or(1))),
            None => Ok(None),
        }
    }

    /// 查一批 ID 里哪些存在。
    pub async fn existing_article_ids(&self, ids: &[ArticleId]) -> AppResult<Vec<ArticleId>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }

        let mut builder = sqlx::QueryBuilder::<Sqlite>::new("SELECT id FROM article WHERE id IN (");
        let mut separated = builder.separated(", ");
        for id in ids {
            separated.push_bind(id);
        }
        builder.push(") ORDER BY id");

        let rows = builder.build().fetch_all(&self.pool).await?;

        Ok(rows
            .iter()
            .filter_map(|r| r.try_get::<i64, _>("id").ok())
            .collect())
    }

    /// 把一篇文章的分类改成目标分类（分类删除的"迁移"策略）。
    pub async fn migrate_category(&self, from_category: i64, to_category: i64) -> AppResult<i64> {
        let now = crate::db::time::format_timestamp(Utc::now());

        let result =
            sqlx::query("UPDATE article SET category_id = ?, updated_at = ? WHERE category_id = ?")
                .bind(to_category)
                .bind(&now)
                .bind(from_category)
                .execute(&self.pool)
                .await?;

        Ok(result.rows_affected() as i64)
    }

    /// 把一篇文章的分类置空（分类删除的"置为未分类"策略）。
    pub async fn uncategorize(&self, category_id: i64) -> AppResult<i64> {
        let now = crate::db::time::format_timestamp(Utc::now());

        let result = sqlx::query(
            "UPDATE article SET category_id = NULL, updated_at = ? WHERE category_id = ?",
        )
        .bind(&now)
        .bind(category_id)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected() as i64)
    }

    /// 删掉某分类下的全部文章（分类删除的"连文章一起删"策略）。
    pub async fn delete_articles_in_category(&self, category_id: i64) -> AppResult<i64> {
        let result = sqlx::query("DELETE FROM article WHERE category_id = ?")
            .bind(category_id)
            .execute(&self.pool)
            .await?;

        Ok(result.rows_affected() as i64)
    }

    /// 查一批文章当前的分类（批量改分类前用）。
    pub async fn category_ids_of(&self, ids: &[ArticleId]) -> AppResult<Vec<Option<i64>>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }

        let mut builder =
            sqlx::QueryBuilder::<Sqlite>::new("SELECT category_id FROM article WHERE id IN (");
        let mut separated = builder.separated(", ");
        for id in ids {
            separated.push_bind(id);
        }
        builder.push(")");

        let rows = builder.build().fetch_all(&self.pool).await?;
        Ok(rows
            .iter()
            .map(|r| r.try_get::<Option<i64>, _>("category_id").ok().flatten())
            .collect())
    }
}
