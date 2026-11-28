//! `has_children` 标志的计算。
//!
//! 单独放一个模块 —— 后台口径与访客口径的差别很容易搞混，
//! 分开放能让两份 SQL 各自独立演进。

use std::collections::{HashMap, HashSet};

use crate::error::AppResult;
use crate::models::drive::DriveNodeId;
use crate::repositories::sqlx::{row_i64, row_opt_i64};

use super::cte::{SQL_HAS_CHILDREN, SQL_VISIBLE_HAS_CHILDREN};
use super::SqlxDriveRepository;

impl SqlxDriveRepository {
    /// 判断某节点是否有子节点（后台口径，不考虑权限）。
    pub async fn has_children(&self, id: DriveNodeId) -> AppResult<bool> {
        let row = sqlx::query(SQL_HAS_CHILDREN)
            .bind(id)
            .fetch_one(&self.pool)
            .await?;

        Ok(row_i64(&row, "has_children")? > 0)
    }

    /// 判断某节点在**访客视角**下是否有可见子节点。
    ///
    /// 访客侧的空私有目录要显示成 `has_children = false` ——
    /// 展开后是空的，前端不该画展开箭头。
    pub async fn has_visible_children(&self, id: DriveNodeId) -> AppResult<bool> {
        let row = sqlx::query(SQL_VISIBLE_HAS_CHILDREN)
            .bind(id)
            .fetch_one(&self.pool)
            .await?;

        Ok(row_i64(&row, "has_children")? > 0)
    }

    /// 批量判断多个节点的真实 `has_children`（后台口径）。
    pub async fn children_flags(
        &self,
        ids: &[DriveNodeId],
    ) -> AppResult<HashMap<DriveNodeId, bool>> {
        let mut flags = HashMap::new();
        if ids.is_empty() {
            return Ok(flags);
        }

        let rows =
            sqlx::query("SELECT DISTINCT parent_id FROM drive_node WHERE parent_id IS NOT NULL")
                .fetch_all(&self.pool)
                .await?;

        let mut parents: HashSet<DriveNodeId> = HashSet::new();
        for r in &rows {
            if let Some(pid) = row_opt_i64(r, "parent_id")? {
                parents.insert(pid);
            }
        }

        for id in ids {
            flags.insert(*id, parents.contains(id));
        }

        Ok(flags)
    }

    /// 批量判断多个节点的访客可见 `has_children`。
    ///
    /// 一次查询算完整棵树的可见性，再按 id 返回 ——
    /// 比逐个调用 N 次快得多。
    pub async fn visible_children_flags(
        &self,
        ids: &[DriveNodeId],
    ) -> AppResult<HashMap<DriveNodeId, bool>> {
        let mut flags = HashMap::new();
        if ids.is_empty() {
            return Ok(flags);
        }

        let parents_with_visible = self.visible_parent_ids().await?;

        for id in ids {
            flags.insert(*id, parents_with_visible.contains(id));
        }

        Ok(flags)
    }

    /// 一次算出"哪些节点在访客视角下有可见子节点"。
    ///
    /// ⚠️ **不按 `kind` 过滤** —— `has_children` 描述的是
    /// "这个目录下有没有可见的子节点"，文件也算子节点。
    /// 只统计目录的话，`images`（下挂一个 b.png）会被算成没有子节点，
    /// 前端就不给展开箭头了。
    async fn visible_parent_ids(&self) -> AppResult<HashSet<DriveNodeId>> {
        let rows = sqlx::query(
            r#"
            WITH RECURSIVE
            walk(id, parent_id, blocked) AS (
                SELECT id, parent_id,
                       CASE WHEN permission = 'private' THEN 1 ELSE 0 END
                FROM drive_node
                WHERE parent_id IS NULL
                UNION ALL
                SELECT c.id, c.parent_id,
                       CASE WHEN w.blocked = 1 OR c.permission = 'private' THEN 1 ELSE 0 END
                FROM drive_node c
                JOIN walk w ON c.parent_id = w.id
            )
            SELECT
                c.id AS child_id,
                c.parent_id AS parent_id,
                w.blocked AS blocked
            FROM drive_node c
            JOIN walk w ON c.id = w.id
            WHERE w.blocked = 0
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        // 有可见子节点的父节点集合
        let mut parents_with_visible: HashSet<DriveNodeId> = HashSet::new();

        for r in &rows {
            if let Some(pid) = row_opt_i64(r, "parent_id")? {
                parents_with_visible.insert(pid);
            }
        }

        Ok(parents_with_visible)
    }
}
