//! 媒体引用仓储：只管 `media_ref` 表的读写，不含业务判断。
//!
//! 权限校验、引用扫描、删除策略都在 `services/media_ref.rs` 里。

use sqlx::{Row, SqlitePool};

use crate::error::AppResult;
use crate::services::media_ref::{MediaRef, MediaRefType};

/// 一条引用关联一篇文章标题（删除保护提示用）。
#[derive(Debug, Clone)]
pub struct MediaRefWithTitle {
    pub ref_type: MediaRefType,
    pub ref_id: i64,
    pub title: String,
}

/// 媒体引用仓储。
#[derive(Clone)]
pub struct SqlxMediaRefRepository {
    pool: SqlitePool,
}

impl SqlxMediaRefRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// 替换某个目标（文章 / 配置项）的全部引用；空集合即清空。
    ///
    /// 在同一个事务里执行，避免"先删后插"中途失败丢掉引用关系。
    pub async fn replace_refs(
        &self,
        node_ids: &[i64],
        ref_type: MediaRefType,
        ref_id: i64,
    ) -> AppResult<()> {
        let mut tx = self.pool.begin().await?;

        sqlx::query("DELETE FROM media_ref WHERE ref_type = ? AND ref_id = ?")
            .bind(ref_type.as_str())
            .bind(ref_id)
            .execute(&mut *tx)
            .await?;

        let now = crate::db::time::format_timestamp(chrono::Utc::now());
        for node_id in node_ids {
            sqlx::query(
                "INSERT OR IGNORE INTO media_ref (node_id, ref_type, ref_id, created_at) \
                 VALUES (?, ?, ?, ?)",
            )
            .bind(node_id)
            .bind(ref_type.as_str())
            .bind(ref_id)
            .bind(&now)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(())
    }

    /// 删除某个目标的全部引用。
    pub async fn delete_refs(&self, ref_type: MediaRefType, ref_id: i64) -> AppResult<()> {
        sqlx::query("DELETE FROM media_ref WHERE ref_type = ? AND ref_id = ?")
            .bind(ref_type.as_str())
            .bind(ref_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// 列出引用某节点的记录（连带目标标题，供删除保护弹窗展示）。
    pub async fn list_refs_for_node(&self, node_id: i64) -> AppResult<Vec<MediaRefWithTitle>> {
        // LEFT JOIN 让"指向已删文章的脏引用"也能被读出来，供巡检与清理。
        let rows = sqlx::query(
            "SELECT m.ref_type, m.ref_id, \
                    COALESCE(a.title, s.site_name, '') AS title \
             FROM media_ref m \
             LEFT JOIN article a ON m.ref_type = 'post' AND a.id = m.ref_id \
             LEFT JOIN site_config s ON m.ref_type = 'settings' AND s.id = m.ref_id \
             WHERE m.node_id = ? \
             ORDER BY m.ref_type, m.ref_id",
        )
        .bind(node_id)
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let raw_type: String = row.try_get("ref_type")?;
            out.push(MediaRefWithTitle {
                ref_type: MediaRefType::parse(&raw_type).unwrap_or(MediaRefType::Post),
                ref_id: row.try_get("ref_id")?,
                title: row.try_get("title")?,
            });
        }
        Ok(out)
    }

    /// 统计某节点的引用总数。
    pub async fn count_for_node(&self, node_id: i64) -> AppResult<i64> {
        let row = sqlx::query("SELECT COUNT(*) AS c FROM media_ref WHERE node_id = ?")
            .bind(node_id)
            .fetch_one(&self.pool)
            .await?;
        Ok(row.get("c"))
    }

    /// 批量统计一组节点的引用数。
    pub async fn counts_for_nodes(
        &self,
        node_ids: &[i64],
    ) -> AppResult<std::collections::HashMap<i64, i64>> {
        let mut out = std::collections::HashMap::new();
        if node_ids.is_empty() {
            return Ok(out);
        }

        // 分批查询，避免超过 SQLite 变量上限（以及一次拼太多占位符）。
        for chunk in node_ids.chunks(400) {
            let placeholders = vec!["?"; chunk.len()].join(", ");
            let sql = format!(
                "SELECT node_id, COUNT(*) AS c FROM media_ref \
                 WHERE node_id IN ({placeholders}) GROUP BY node_id"
            );
            let mut query = sqlx::query(&sql);
            for id in chunk {
                query = query.bind(*id);
            }
            for row in query.fetch_all(&self.pool).await? {
                out.insert(row.get("node_id"), row.get("c"));
            }
        }
        Ok(out)
    }

    /// 列出子树内所有节点的 ID（删除保护要算整棵子树的引用）。
    pub async fn subtree_node_ids(&self, root_id: i64) -> AppResult<Vec<i64>> {
        let rows = sqlx::query(
            "WITH RECURSIVE sub(id) AS ( \
                SELECT id FROM drive_node WHERE id = ? \
                UNION ALL \
                SELECT c.id FROM drive_node c JOIN sub s ON c.parent_id = s.id \
             ) SELECT id FROM sub",
        )
        .bind(root_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.iter().map(|r| r.get::<i64, _>("id")).collect())
    }

    /// 批量统计子树内所有节点的引用明细。
    pub async fn list_refs_for_nodes(&self, node_ids: &[i64]) -> AppResult<Vec<MediaRefWithTitle>> {
        let mut out = Vec::new();
        for chunk in node_ids.chunks(400) {
            let placeholders = vec!["?"; chunk.len()].join(", ");
            let sql = format!(
                "SELECT m.node_id, m.ref_type, m.ref_id, \
                        COALESCE(a.title, s.site_name, '') AS title \
                 FROM media_ref m \
                 LEFT JOIN article a ON m.ref_type = 'post' AND a.id = m.ref_id \
                 LEFT JOIN site_config s ON m.ref_type = 'settings' AND s.id = m.ref_id \
                 WHERE m.node_id IN ({placeholders}) \
                 ORDER BY m.node_id, m.ref_type, m.ref_id"
            );
            let mut query = sqlx::query(&sql);
            for id in chunk {
                query = query.bind(*id);
            }
            for row in query.fetch_all(&self.pool).await? {
                let raw_type: String = row.try_get("ref_type")?;
                out.push(MediaRefWithTitle {
                    ref_type: MediaRefType::parse(&raw_type).unwrap_or(MediaRefType::Post),
                    ref_id: row.try_get("ref_id")?,
                    title: row.try_get("title")?,
                });
            }
        }
        Ok(out)
    }

    /// 返回所有引用行（R-07 巡检用）。
    pub async fn list_all(&self) -> AppResult<Vec<MediaRef>> {
        let rows = sqlx::query(
            "SELECT node_id, ref_type, ref_id, created_at FROM media_ref \
             ORDER BY node_id, ref_type, ref_id",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let raw_type: String = row.try_get("ref_type")?;
            out.push(MediaRef {
                node_id: row.try_get("node_id")?,
                ref_type: MediaRefType::parse(&raw_type).unwrap_or(MediaRefType::Post),
                ref_id: row.try_get("ref_id")?,
            });
        }
        Ok(out)
    }

    /// 按 ID 列出还存在的文章 ID。
    pub async fn existing_article_ids(&self, ids: &[i64]) -> AppResult<Vec<i64>> {
        self.existing_ids("article", ids).await
    }

    /// 按 ID 列出还存在的站点配置 ID。
    pub async fn existing_config_ids(&self, ids: &[i64]) -> AppResult<Vec<i64>> {
        self.existing_ids("site_config", ids).await
    }

    async fn existing_ids(&self, table: &str, ids: &[i64]) -> AppResult<Vec<i64>> {
        let mut out = Vec::new();
        for chunk in ids.chunks(400) {
            let placeholders = vec!["?"; chunk.len()].join(", ");
            let sql = format!("SELECT id FROM {table} WHERE id IN ({placeholders})");
            let mut query = sqlx::query(&sql);
            for id in chunk {
                query = query.bind(*id);
            }
            for row in query.fetch_all(&self.pool).await? {
                out.push(row.get("id"));
            }
        }
        Ok(out)
    }

    /// 删除指定目标集合之外的脏引用。
    pub async fn delete_dirty_refs(
        &self,
        ref_type: MediaRefType,
        valid_ids: &[i64],
    ) -> AppResult<i64> {
        let mut tx = self.pool.begin().await?;
        let mut total = 0i64;

        if valid_ids.is_empty() {
            let deleted = sqlx::query("DELETE FROM media_ref WHERE ref_type = ?")
                .bind(ref_type.as_str())
                .execute(&mut *tx)
                .await?
                .rows_affected() as i64;
            total += deleted;
        } else {
            for chunk in valid_ids.chunks(400) {
                let placeholders = vec!["?"; chunk.len()].join(", ");
                let sql = format!(
                    "DELETE FROM media_ref WHERE ref_type = ? AND ref_id NOT IN ({placeholders})"
                );
                let mut query = sqlx::query(&sql).bind(ref_type.as_str());
                for id in chunk {
                    query = query.bind(*id);
                }
                total += query.execute(&mut *tx).await?.rows_affected() as i64;
            }
        }

        tx.commit().await?;
        Ok(total)
    }
}
