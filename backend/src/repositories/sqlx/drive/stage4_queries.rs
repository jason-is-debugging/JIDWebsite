//! 阶段四扩展查询：首页最新文件、文件搜索、最新公开文章。
//!
//! 三类查询都把可见性条件写在 SQL 的 `WHERE` 里 ——
//! 私有节点 / 私有文章根本不进结果集，不在内存里过滤。

use crate::error::AppResult;
use crate::models::blog::Article;
use crate::models::drive::{DriveNode, DriveNodeId};
use crate::repositories::sqlx::{row_i64, row_opt_string, row_string, row_timestamp};

use super::{map_node, SqlxDriveRepository};

/// 首页「最新文件」条目。
#[derive(Debug, Clone)]
pub struct HomeFile {
    pub node: DriveNode,
    /// 完整所属路径（不含自身文件名），根目录直属文件为空串。
    pub parent_path: String,
}

/// 搜索结果条目。
#[derive(Debug, Clone)]
pub struct SearchHit {
    pub node: DriveNode,
    /// 从根到自身的完整路径（不含前导斜杠）。
    pub full_path: String,
}

impl SqlxDriveRepository {
    /// 首页最新公开文件：只取**实际生效为公开**的文件节点。
    ///
    /// 自顶向下递归 CTE 一次算出整棵树的可见性，再按 `created_at DESC, id DESC` 取前 N 条。
    pub async fn list_latest_public_files(&self, limit: i64) -> AppResult<Vec<HomeFile>> {
        let rows = sqlx::query(
            r#"
            WITH RECURSIVE walk(id, parent_id, blocked) AS (
                SELECT id, parent_id,
                       CASE WHEN permission = 'private' THEN 1 ELSE 0 END
                FROM drive_node WHERE parent_id IS NULL
                UNION ALL
                SELECT c.id, c.parent_id,
                       CASE WHEN w.blocked = 1 OR c.permission = 'private' THEN 1 ELSE 0 END
                FROM drive_node c JOIN walk w ON c.parent_id = w.id
            )
            SELECT n.id, n.parent_id, n.name, n.kind, n.path, n.size, n.mime,
                   n.permission, n.sort_order, n.created_at, n.updated_at,
                   COALESCE(p.path, '') AS parent_path
            FROM drive_node n
            JOIN walk w ON w.id = n.id
            LEFT JOIN drive_node p ON p.id = n.parent_id
            WHERE w.blocked = 0 AND n.kind = 'file'
            ORDER BY n.created_at DESC, n.id DESC
            LIMIT ?
            "#,
        )
        .bind(limit.max(0))
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in &rows {
            out.push(HomeFile {
                node: map_node(r)?,
                parent_path: row_string(r, "parent_path")?,
            });
        }
        Ok(out)
    }

    /// 按文件名模糊搜索。
    ///
    /// `keyword` 为空返回空列表；`%` 与 `_` 转义，避免被当成 LIKE 通配符。
    /// `role = guest` 时在 SQL 层剪掉所有不可见节点（含被 private 祖先阻断的）。
    pub async fn search_by_name(
        &self,
        keyword: &str,
        role: SearchRole,
        limit: i64,
    ) -> AppResult<Vec<SearchHit>> {
        let trimmed = keyword.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }

        let escaped = trimmed
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        let pattern = format!("%{escaped}%");

        let sql = match role {
            SearchRole::Admin => {
                "SELECT n.id, n.parent_id, n.name, n.kind, n.path, n.size, n.mime, \
                        n.permission, n.sort_order, n.created_at, n.updated_at, \
                        COALESCE(n.path, '') AS full_path \
                 FROM drive_node n \
                 WHERE n.name LIKE ? ESCAPE '\\' AND n.kind = 'file' \
                 ORDER BY n.name ASC, n.id ASC LIMIT ?"
            }
            SearchRole::Guest => {
                "WITH RECURSIVE walk(id, parent_id, blocked) AS ( \
                    SELECT id, parent_id, CASE WHEN permission = 'private' THEN 1 ELSE 0 END \
                    FROM drive_node WHERE parent_id IS NULL \
                    UNION ALL \
                    SELECT c.id, c.parent_id, \
                           CASE WHEN w.blocked = 1 OR c.permission = 'private' THEN 1 ELSE 0 END \
                    FROM drive_node c JOIN walk w ON c.parent_id = w.id \
                 ) \
                 SELECT n.id, n.parent_id, n.name, n.kind, n.path, n.size, n.mime, \
                        n.permission, n.sort_order, n.created_at, n.updated_at, \
                        COALESCE(n.path, '') AS full_path \
                 FROM drive_node n JOIN walk w ON w.id = n.id \
                 WHERE w.blocked = 0 AND n.kind = 'file' AND n.name LIKE ? ESCAPE '\\' \
                 ORDER BY n.name ASC, n.id ASC LIMIT ?"
            }
        };

        let rows = sqlx::query(sql)
            .bind(pattern)
            .bind(limit.clamp(1, 100))
            .fetch_all(&self.pool)
            .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in &rows {
            out.push(SearchHit {
                node: map_node(r)?,
                full_path: row_string(r, "full_path")?,
            });
        }
        Ok(out)
    }

    /// 访客侧最新公开文章（置顶优先，发布时间倒序）。
    pub async fn list_latest_public_articles(&self, limit: i64) -> AppResult<Vec<Article>> {
        let rows = sqlx::query(
            "SELECT id, title, slug, summary, content_md, cover_node_id, cover_url, \
                    category_id, visibility, is_top, view_count, published_at, source, \
                    revision, original_md, created_at, updated_at \
             FROM article WHERE visibility = 'public' \
             ORDER BY is_top DESC, COALESCE(published_at, '') DESC, id DESC LIMIT ?",
        )
        .bind(limit.max(0))
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in &rows {
            out.push(crate::repositories::sqlx::blog::map_article(r)?);
        }
        Ok(out)
    }

    /// 取所有公开文章的 slug（sitemap 用）。
    pub async fn list_public_article_slugs(&self) -> AppResult<Vec<(i64, String, Option<String>)>> {
        let rows = sqlx::query(
            "SELECT id, slug, updated_at FROM article WHERE visibility = 'public' \
             ORDER BY published_at DESC, id DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in &rows {
            out.push((
                row_i64(r, "id")?,
                row_string(r, "slug")?,
                row_opt_string(r, "updated_at")?,
            ));
        }
        Ok(out)
    }

    /// 下载计数 +1，返回最新计数。
    pub async fn increment_download_count(&self, id: DriveNodeId) -> AppResult<i64> {
        let row = sqlx::query(
            "UPDATE drive_node SET download_count = download_count + 1 \
             WHERE id = ? RETURNING download_count",
        )
        .bind(id)
        .fetch_one(&self.pool)
        .await?;
        row_i64(&row, "download_count")
    }

    /// 取下载计数。
    pub async fn download_count(&self, id: DriveNodeId) -> AppResult<i64> {
        let row = sqlx::query("SELECT download_count FROM drive_node WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => Ok(row_i64(&r, "download_count")?),
            None => Ok(0),
        }
    }

    /// 批量取下载计数。
    pub async fn download_counts(
        &self,
        ids: &[DriveNodeId],
    ) -> AppResult<std::collections::HashMap<DriveNodeId, i64>> {
        let mut out = std::collections::HashMap::new();
        for chunk in ids.chunks(400) {
            let placeholders = vec!["?"; chunk.len()].join(", ");
            let sql =
                format!("SELECT id, download_count FROM drive_node WHERE id IN ({placeholders})");
            let mut query = sqlx::query(&sql);
            for id in chunk {
                query = query.bind(*id);
            }
            for r in query.fetch_all(&self.pool).await? {
                out.insert(row_i64(&r, "id")?, row_i64(&r, "download_count")?);
            }
        }
        Ok(out)
    }

    /// 后台按节点 ID 查完整路径（编辑保存用）。
    pub async fn node_path(&self, id: DriveNodeId) -> AppResult<Option<(String, String, i64)>> {
        let row = sqlx::query("SELECT path, name, size FROM drive_node WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => Ok(Some((
                row_string(&r, "path")?,
                row_string(&r, "name")?,
                row_i64(&r, "size")?,
            ))),
            None => Ok(None),
        }
    }

    /// 原子更新文件内容大小与修改时间。
    pub async fn update_file_content(
        &self,
        id: DriveNodeId,
        size: i64,
        updated_at: &str,
    ) -> AppResult<()> {
        sqlx::query(
            "UPDATE drive_node SET size = ?, updated_at = ?, mime = 'text/markdown' WHERE id = ?",
        )
        .bind(size)
        .bind(updated_at)
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// 取节点创建时间（巡检用）。
    pub async fn node_timestamps(&self, id: DriveNodeId) -> AppResult<Option<(String, String)>> {
        let row = sqlx::query("SELECT created_at, updated_at FROM drive_node WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => Ok(Some((
                row_string(&r, "created_at")?,
                row_timestamp(&r, "updated_at")?.to_rfc3339(),
            ))),
            None => Ok(None),
        }
    }
}

/// 搜索角色。决定 SQL 层是否剪枝。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchRole {
    Guest,
    Admin,
}
