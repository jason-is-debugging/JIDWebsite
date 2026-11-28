//! 写入：新建、改名、移动、删除、改权限。

use chrono::Utc;
use sqlx::Row;

use crate::error::{AppError, AppResult};
use crate::models::drive::{DriveNodeId, DriveNodeKind, DrivePermission};
use crate::repositories::sqlx::row_i64;

use super::is_unique_violation;
use super::SqlxDriveRepository;

/// 新建节点的入参。
#[derive(Debug, Clone)]
pub struct NewDriveNode {
    pub parent_id: Option<DriveNodeId>,
    pub name: String,
    pub kind: DriveNodeKind,
    pub path: String,
    pub size: i64,
    pub mime: Option<String>,
    pub permission: DrivePermission,
    pub sort_order: i32,
}

impl SqlxDriveRepository {
    /// 新建节点。
    ///
    /// 同级重名由唯一索引 `uq_drive_node_parent_name` 拦下，
    /// 返回 `None` 表示冲突。
    pub async fn insert(&self, node: &NewDriveNode) -> AppResult<Option<DriveNodeId>> {
        let now = crate::db::time::format_timestamp(Utc::now());

        let result = sqlx::query(
            "INSERT INTO drive_node \
             (parent_id, name, kind, path, size, mime, permission, sort_order, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(node.parent_id)
        .bind(&node.name)
        .bind(node.kind.as_str())
        .bind(&node.path)
        .bind(node.size)
        .bind(&node.mime)
        .bind(node.permission.as_str())
        .bind(node.sort_order)
        .bind(&now)
        .bind(&now)
        .fetch_optional(&self.pool)
        .await;

        match result {
            Ok(Some(r)) => Ok(Some(row_i64(&r, "id")?)),
            Ok(None) => Ok(None),
            Err(e) if is_unique_violation(&e) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// 改节点名。
    ///
    /// 目录改名时**子树的 `path` 不变** —— 子树路径里不含父节点的名字。
    pub async fn rename(&self, id: DriveNodeId, name: &str, path: &str) -> AppResult<bool> {
        let now = crate::db::time::format_timestamp(Utc::now());

        let result =
            sqlx::query("UPDATE drive_node SET name = ?, path = ?, updated_at = ? WHERE id = ?")
                .bind(name)
                .bind(path)
                .bind(&now)
                .bind(id)
                .execute(&self.pool)
                .await;

        match result {
            Ok(r) => Ok(r.rows_affected() > 0),
            Err(e) if is_unique_violation(&e) => Ok(false),
            Err(e) => Err(e.into()),
        }
    }

    /// 移动节点：在**一个事务里**更新整棵子树的 `path` 与 `parent_id`。
    ///
    /// 事务是硬要求（数据模型 §1.3.4 第 3 条）：树的 `path` 是前缀关系，
    /// 中途失败会让子树的 `path` 与父节点脱节。
    pub async fn move_subtree(
        &self,
        id: DriveNodeId,
        new_parent_id: DriveNodeId,
        new_path: &str,
    ) -> AppResult<bool> {
        let now = crate::db::time::format_timestamp(Utc::now());
        let mut tx = self.pool.begin().await?;

        // 旧路径前缀 → 新路径前缀。整个子树按前缀替换。
        let old_path: String = sqlx::query("SELECT path FROM drive_node WHERE id = ?")
            .bind(id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| AppError::Internal(format!("移动前读取节点路径失败：{e}")))?
            .try_get::<String, _>("path")
            .map_err(|e| AppError::Internal(format!("读取节点路径失败：{e}")))?;

        let update = sqlx::query(
            r#"
            UPDATE drive_node
            SET path = ? || SUBSTR(path, ?), updated_at = ?
            WHERE path = ? OR path LIKE ? || '/%'
            "#,
        )
        .bind(new_path)
        .bind(old_path.len() as i64 + 1)
        .bind(&now)
        .bind(&old_path)
        .bind(&old_path)
        .execute(&mut *tx)
        .await;

        if let Err(e) = update {
            if is_unique_violation(&e) {
                tx.rollback().await.ok();
                return Ok(false);
            }
            return Err(e.into());
        }

        // 节点自身改父级。放在最后 —— 前缀替换已经把自身路径算对了。
        let update_self =
            sqlx::query("UPDATE drive_node SET parent_id = ?, updated_at = ? WHERE id = ?")
                .bind(new_parent_id)
                .bind(&now)
                .bind(id)
                .execute(&mut *tx)
                .await;

        if let Err(e) = update_self {
            if is_unique_violation(&e) {
                tx.rollback().await.ok();
                return Ok(false);
            }
            return Err(e.into());
        }

        tx.commit().await?;
        Ok(true)
    }

    /// 删除节点（子树靠 `ON DELETE CASCADE` 自动删）。
    pub async fn delete(&self, id: DriveNodeId) -> AppResult<bool> {
        let result = sqlx::query("DELETE FROM drive_node WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// 改节点的 MIME 类型。改名后扩展名变了要重算。
    pub async fn set_mime(&self, id: DriveNodeId, mime: Option<String>) -> AppResult<bool> {
        let now = crate::db::time::format_timestamp(Utc::now());

        let result = sqlx::query("UPDATE drive_node SET mime = ?, updated_at = ? WHERE id = ?")
            .bind(&mime)
            .bind(&now)
            .bind(id)
            .execute(&self.pool)
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// 改单个节点的权限标记。
    pub async fn set_permission(
        &self,
        id: DriveNodeId,
        permission: DrivePermission,
    ) -> AppResult<bool> {
        let now = crate::db::time::format_timestamp(Utc::now());

        let result =
            sqlx::query("UPDATE drive_node SET permission = ?, updated_at = ? WHERE id = ?")
                .bind(permission.as_str())
                .bind(&now)
                .bind(id)
                .execute(&self.pool)
                .await?;

        Ok(result.rows_affected() > 0)
    }

    /// 批量改权限标记。**在一个事务里** —— 部分成功不是好结果。
    pub async fn set_permissions_batch(
        &self,
        ids: &[DriveNodeId],
        permission: DrivePermission,
    ) -> AppResult<usize> {
        if ids.is_empty() {
            return Ok(0);
        }

        let now = crate::db::time::format_timestamp(Utc::now());
        let mut tx = self.pool.begin().await?;

        let mut updated = 0usize;
        for id in ids {
            let result =
                sqlx::query("UPDATE drive_node SET permission = ?, updated_at = ? WHERE id = ?")
                    .bind(permission.as_str())
                    .bind(&now)
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;

            updated += result.rows_affected() as usize;
        }

        tx.commit().await?;
        Ok(updated)
    }

    /// 确保根节点存在。启动兜底用（迁移里已插入，这里防手工改库的情况）。
    pub async fn ensure_root(&self) -> AppResult<DriveNodeId> {
        if let Some(root) = self.find_root().await? {
            return Ok(root.id);
        }

        let now = crate::db::time::format_timestamp(Utc::now());

        let result = sqlx::query(
            "INSERT INTO drive_node \
             (parent_id, name, kind, path, size, mime, permission, sort_order, created_at, updated_at) \
             VALUES (NULL, ?, 'dir', '', 0, NULL, 'public', 0, ?, ?) RETURNING id",
        )
        .bind(crate::services::drive_name::ROOT_NODE_NAME)
        .bind(&now)
        .bind(&now)
        .fetch_optional(&self.pool)
        .await?;

        match result {
            Some(r) => Ok(row_i64(&r, "id")?),
            // 并发启动时另一个请求插进来了 —— 读回那个。
            None => self
                .find_root()
                .await?
                .map(|n| n.id)
                .ok_or_else(|| AppError::Internal("创建根节点后仍读不到根节点".to_string())),
        }
    }
}
