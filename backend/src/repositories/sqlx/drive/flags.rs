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

#[cfg(test)]
mod tests {
    use super::*;

    /// 建一棵内存库里的测试树。
    ///
    /// 根节点（`id=1`）由迁移插入，这里只补子节点。
    /// 结构（刻意覆盖三种空态场景）：
    /// ```text
    /// 1 root（迁移插入）
    /// ├── 2 empty      (真的没有子节点)
    /// ├── 3 pruned     (唯一子节点 6 是 private)
    /// │   └── 6 secret (private)
    /// └── 4 open       (唯一子节点 5 是 public)
    ///     └── 5 visible (public)
    /// ```
    async fn seed_pool() -> sqlx::SqlitePool {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("内存库应当能连上");

        crate::db::migrate::run_migrations(&pool)
            .await
            .expect("迁移应当成功");

        for (id, parent, name, kind, permission) in [
            (2i64, 1i64, "empty", "dir", "public"),
            (3, 1, "pruned", "dir", "public"),
            (4, 1, "open", "dir", "public"),
            (5, 4, "visible", "dir", "public"),
            (6, 3, "secret", "dir", "private"),
        ] {
            sqlx::query(
                "INSERT INTO drive_node \
                 (id, parent_id, name, kind, path, size, permission, sort_order, created_at, updated_at) \
                 VALUES (?, ?, ?, ?, ?, 0, ?, 0, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            )
            .bind(id)
            .bind(parent)
            .bind(name)
            .bind(kind)
            .bind(name)
            .bind(permission)
            .execute(&pool)
            .await
            .expect("插入节点应当成功");
        }

        pool
    }

    /// 真的空目录 → `has_children` 为 `false`。
    #[tokio::test]
    async fn has_children_is_false_for_really_empty_dir() {
        let pool = seed_pool().await;
        let repo = SqlxDriveRepository::new(pool);

        assert!(
            !repo.has_children(2).await.expect("查询应当成功"),
            "真的没有子节点的目录，has_children 应当是 false"
        );
    }

    /// 子节点全是私有的目录 → `has_children` 为 `true`（真实口径）。
    ///
    /// ⚠️ 这是访客空态判定的关键：剪枝后访客看不到 `secret`，
    /// 但"这个目录里有东西"是事实 —— 前端要显示「没有公开内容」而不是「目录是空的」。
    #[tokio::test]
    async fn has_children_is_true_when_only_child_is_private() {
        let pool = seed_pool().await;
        let repo = SqlxDriveRepository::new(pool);

        assert!(
            repo.has_children(3).await.expect("查询应当成功"),
            "子节点全私有也是**实际有子节点**，has_children 应当是 true"
        );
    }

    /// 有公开子节点的目录 → `has_children` 为 `true`。
    #[tokio::test]
    async fn has_children_is_true_when_public_child_exists() {
        let pool = seed_pool().await;
        let repo = SqlxDriveRepository::new(pool);

        assert!(
            repo.has_children(4).await.expect("查询应当成功"),
            "有公开子节点，has_children 应当是 true"
        );
    }

    /// 根目录按实际子节点数算。
    #[tokio::test]
    async fn has_children_of_root_counts_real_children() {
        let pool = seed_pool().await;
        let repo = SqlxDriveRepository::new(pool);

        assert!(
            repo.has_children(1).await.expect("查询应当成功"),
            "根目录下有三个目录，has_children 应当是 true"
        );
    }

    /// 访客可见口径与真实口径在"子节点全私有"时**必须不同** ——
    /// 这正是两个口径要分开的原因。
    #[tokio::test]
    async fn visible_and_real_children_flags_differ_for_pruned_dir() {
        let pool = seed_pool().await;
        let repo = SqlxDriveRepository::new(pool);

        let real = repo.has_children(3).await.expect("查询应当成功");
        let visible = repo.has_visible_children(3).await.expect("查询应当成功");

        assert!(real, "真实口径：目录 3 确实有子节点");
        assert!(!visible, "访客口径：目录 3 的子节点全是私有的，剪枝后为空");
    }
}
