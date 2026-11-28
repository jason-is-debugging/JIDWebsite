//! 读取：按 ID 取、列子节点、祖先链、子树统计。

use crate::error::AppResult;
use crate::models::drive::{DriveAncestor, DriveNode, DriveNodeId};
use crate::repositories::sqlx::{row_i64, row_opt_i64, row_string};

use super::cte::{
    CTE_PERMISSION_EDGES, NODE_COLUMNS, NODE_COLUMNS_BY_ID, NODE_COLUMNS_BY_PATH,
    SQL_SINGLE_PERMISSION,
};
use super::{
    map_node, map_node_with_permission, map_nodes_with_permission, DriveNodeWithPermission,
    PermissionResolution, SqlxDriveRepository,
};
/// 子树统计。
#[derive(Debug, Clone, Copy, Default)]
pub struct SubtreeStats {
    /// 节点总数（含被删的那个）。
    pub total_nodes: i64,
    pub files: i64,
    pub dirs: i64,
    /// 被删文件的 `size` 之和。
    pub bytes: i64,
}

impl SqlxDriveRepository {
    /// 按 ID 取节点（不含权限计算）。
    pub async fn find(&self, id: DriveNodeId) -> AppResult<Option<DriveNode>> {
        let row = sqlx::query(NODE_COLUMNS_BY_ID)
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;

        match row {
            Some(r) => Ok(Some(map_node(&r)?)),
            None => Ok(None),
        }
    }

    /// 按 ID 取节点**并算出生效权限**。
    ///
    /// 走单节点的下溯算法 —— 单节点场景没有兄弟节点混淆，不需要 `cand_id`。
    pub async fn find_with_permission(
        &self,
        id: DriveNodeId,
    ) -> AppResult<Option<DriveNodeWithPermission>> {
        let row = sqlx::query(SQL_SINGLE_PERMISSION)
            // 节点 ID 在这条 SQL 里出现两次（CTE 锚点与外层 WHERE），要绑定两次。
            .bind(id)
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;

        match row {
            Some(r) => Ok(Some(map_node_with_permission(&r)?)),
            None => Ok(None),
        }
    }

    /// 只算一个节点的生效权限。
    pub async fn resolve_permission(
        &self,
        id: DriveNodeId,
    ) -> AppResult<Option<PermissionResolution>> {
        let row = sqlx::query(
            r#"
            WITH RECURSIVE chain(id, parent_id, permission, depth) AS (
                SELECT id, parent_id, permission, 0
                FROM drive_node WHERE id = ?
                UNION ALL
                SELECT p.id, p.parent_id, p.permission, c.depth + 1
                FROM chain c JOIN drive_node p ON p.id = c.parent_id
            )
            SELECT
                CASE
                    WHEN EXISTS (SELECT 1 FROM chain c WHERE c.permission = 'private')
                    THEN 'private'
                    ELSE COALESCE((
                        SELECT c.permission FROM chain c
                        WHERE c.permission != 'inherit'
                        ORDER BY c.depth ASC LIMIT 1
                    ), 'public')
                END AS effective_permission,
                (SELECT c.id FROM chain c
                 WHERE c.permission != 'inherit'
                 ORDER BY c.depth ASC LIMIT 1) AS permission_source_node_id,
                (SELECT c.id FROM chain c
                 WHERE c.depth > 0 AND c.permission = 'private'
                 ORDER BY c.depth ASC LIMIT 1) AS blocked_by_node_id
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => Ok(Some(PermissionResolution {
                effective_permission: super::parse_effective(&row_string(
                    &r,
                    "effective_permission",
                )?),
                permission_source_node_id: row_opt_i64(&r, "permission_source_node_id")?,
                blocked_by_node_id: row_opt_i64(&r, "blocked_by_node_id")?,
            })),
            None => Ok(None),
        }
    }

    /// 列某目录的子节点，**剪枝**（只返回访客可见的）。
    ///
    /// 剪枝发生在 SQL 的 `WHERE effective_permission = 'public'` 上 ——
    /// 私有节点根本不进结果集，不是查出来再在内存里 filter。
    pub async fn list_visible_children(
        &self,
        parent_id: DriveNodeId,
    ) -> AppResult<Vec<DriveNodeWithPermission>> {
        let sql = format!(
            "{CTE_PERMISSION_EDGES} SELECT * FROM computed \
             WHERE effective_permission = 'public' \
             ORDER BY kind ASC, name ASC"
        );

        // `parent_id` 在 CTE 里出现两次（锚点与最终 WHERE），要绑定两次。
        let rows = sqlx::query(&sql)
            .bind(parent_id)
            .bind(parent_id)
            .fetch_all(&self.pool)
            .await?;

        map_nodes_with_permission(&rows)
    }

    /// 列某目录的子节点，**不剪枝**（后台用）。
    pub async fn list_all_children(
        &self,
        parent_id: DriveNodeId,
    ) -> AppResult<Vec<DriveNodeWithPermission>> {
        let sql =
            format!("{CTE_PERMISSION_EDGES} SELECT * FROM computed ORDER BY kind ASC, name ASC");

        // `parent_id` 在 CTE 里出现两次（锚点与最终 WHERE），要绑定两次。
        let rows = sqlx::query(&sql)
            .bind(parent_id)
            .bind(parent_id)
            .fetch_all(&self.pool)
            .await?;

        map_nodes_with_permission(&rows)
    }

    /// 取某节点的祖先链，从根到直接父节点，**不含自身**。
    pub async fn ancestors(&self, id: DriveNodeId) -> AppResult<Vec<DriveAncestor>> {
        let rows = sqlx::query(
            r#"
            WITH RECURSIVE up(id, parent_id, name, path, depth) AS (
                SELECT id, parent_id, name, path, 0 FROM drive_node WHERE id = ?
                UNION ALL
                SELECT p.id, p.parent_id, p.name, p.path, u.depth + 1
                FROM up u JOIN drive_node p ON p.id = u.parent_id
            )
            SELECT id, name, path FROM up WHERE depth > 0 ORDER BY depth DESC
            "#,
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(DriveAncestor {
                id: row_i64(&r, "id")?,
                name: row_string(&r, "name")?,
                path: row_string(&r, "path")?,
            });
        }

        Ok(out)
    }

    /// 判断目标目录是否是某节点的后代（含自身）。
    ///
    /// 契约后台 §5.7.1 的下钻递归 CTE —— **必须在数据库层完成**，
    /// 不能查出来在内存里判断。
    pub async fn is_descendant(
        &self,
        node_id: DriveNodeId,
        candidate_id: DriveNodeId,
    ) -> AppResult<bool> {
        let row = sqlx::query(
            r#"
            WITH RECURSIVE descendants(id) AS (
                SELECT id FROM drive_node WHERE parent_id = ?
                UNION ALL
                SELECT c.id FROM drive_node c JOIN descendants d ON c.parent_id = d.id
            )
            SELECT EXISTS(
                SELECT 1 FROM descendants WHERE id = ?
            ) AS is_descendant
            "#,
        )
        .bind(node_id)
        .bind(candidate_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(row_i64(&row, "is_descendant")? > 0)
    }

    /// 统计子树的节点数、文件数、目录数与总字节数。
    ///
    /// 删除前要拿到真实数字（契约后台 §1.8）—— **必须先统计再删**。
    pub async fn subtree_stats(&self, id: DriveNodeId) -> AppResult<SubtreeStats> {
        let row = sqlx::query(
            r#"
            WITH RECURSIVE sub(id, kind, size) AS (
                SELECT id, kind, size FROM drive_node WHERE id = ?
                UNION ALL
                SELECT c.id, c.kind, c.size FROM drive_node c JOIN sub s ON c.parent_id = s.id
            )
            SELECT
                COUNT(*) AS total,
                SUM(CASE WHEN kind = 'file' THEN 1 ELSE 0 END) AS files,
                SUM(CASE WHEN kind = 'dir' THEN 1 ELSE 0 END) AS dirs,
                SUM(CASE WHEN kind = 'file' THEN size ELSE 0 END) AS bytes
            FROM sub
            "#,
        )
        .bind(id)
        .fetch_one(&self.pool)
        .await?;

        Ok(SubtreeStats {
            total_nodes: row_i64(&row, "total")?,
            files: row_i64(&row, "files")?,
            dirs: row_i64(&row, "dirs")?,
            bytes: row_i64(&row, "bytes")?,
        })
    }

    /// 列出子树的全部节点（删除时用来算路径前缀）。
    pub async fn list_subtree(&self, id: DriveNodeId) -> AppResult<Vec<DriveNode>> {
        let rows = sqlx::query(
            r#"
            WITH RECURSIVE sub(id) AS (
                SELECT id FROM drive_node WHERE id = ?
                UNION ALL
                SELECT c.id FROM drive_node c JOIN sub s ON c.parent_id = s.id
            )
            SELECT n.id, n.parent_id, n.name, n.kind, n.path, n.size, n.mime,
                   n.permission, n.sort_order, n.created_at, n.updated_at
            FROM drive_node n JOIN sub s ON n.id = s.id
            "#,
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(map_node(&r)?);
        }

        Ok(out)
    }

    /// 取根节点。
    pub async fn find_root(&self) -> AppResult<Option<DriveNode>> {
        let row = sqlx::query(&format!("{NODE_COLUMNS} WHERE parent_id IS NULL LIMIT 1"))
            .fetch_optional(&self.pool)
            .await?;

        match row {
            Some(r) => Ok(Some(map_node(&r)?)),
            None => Ok(None),
        }
    }

    /// 按路径反查节点（巡检用）。
    pub async fn find_by_path(&self, path: &str) -> AppResult<Option<DriveNode>> {
        let row = sqlx::query(NODE_COLUMNS_BY_PATH)
            .bind(path)
            .fetch_optional(&self.pool)
            .await?;

        match row {
            Some(r) => Ok(Some(map_node(&r)?)),
            None => Ok(None),
        }
    }
}
