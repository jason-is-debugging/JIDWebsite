//! 权限剪枝用的递归 CTE 与相关 SQL 常量。
//!
//! 单独放一个模块 —— 这些 SQL 是整个网盘权限模型的**核心**，
//! 混在查询代码里容易被忽略。

/// 递归 CTE 的公共部分：展开每个候选节点自己的祖先链。
///
/// **关键设计**：`cand_id` 列让每个候选节点独立展开自己的祖先链。
///
/// 为什么不能省掉它：直觉写法是把 `WHERE parent_id = ?` 的所有结果
/// 作为锚点，让它们共享一条祖先链 —— 那是错的。兄弟节点各自的后代会被混进
/// 同一条链，`EXISTS (permission = 'private')` 会把**一个分支的 private
/// 传染给所有兄弟**。
///
/// 实测反例：`media` 下有 `images`(inherit)、`secret`(private)、`hidden`(inherit)，
/// 错误写法会判定 `images` 也是 private —— 但它的祖先链上根本没有 private。
///
/// ⚠️ **参数用位置占位符 `?`，不用 `:name`** —— sqlx 的 SQLite 驱动
/// 不支持 `:name` 语法（会报 "unsupported SQL parameter format"）。
/// `parent_id` 在这条 SQL 里出现两次，因此调用方要**绑定两次**。
pub const CTE_PERMISSION_EDGES: &str = r#"
WITH RECURSIVE
edges(cand_id, anc_id, anc_parent_id, permission, depth) AS (
    SELECT c.id, c.id, c.parent_id, c.permission, 0
    FROM drive_node c
    WHERE c.parent_id = ?
    UNION ALL
    SELECT e.cand_id, p.id, p.parent_id, p.permission, e.depth + 1
    FROM edges e
    JOIN drive_node p ON p.id = e.anc_parent_id
),
per_cand AS (
    SELECT
        e.cand_id,
        CASE
            WHEN EXISTS (
                SELECT 1 FROM edges x
                WHERE x.cand_id = e.cand_id AND x.permission = 'private'
            ) THEN 'private'
            ELSE COALESCE((
                SELECT y.permission FROM edges y
                WHERE y.cand_id = e.cand_id AND y.permission != 'inherit'
                ORDER BY y.depth ASC LIMIT 1
            ), 'public')
        END AS effective_permission,
        (SELECT z.anc_id FROM edges z
         WHERE z.cand_id = e.cand_id AND z.permission != 'inherit'
         ORDER BY z.depth ASC LIMIT 1) AS permission_source_node_id,
        (SELECT w.anc_id FROM edges w
         WHERE w.cand_id = e.cand_id AND w.depth > 0 AND w.permission = 'private'
         ORDER BY w.depth ASC LIMIT 1) AS blocked_by_node_id
    FROM edges e
    GROUP BY e.cand_id
),
computed AS (
    SELECT
        c.id, c.parent_id, c.name, c.kind, c.path, c.size, c.mime,
        c.permission, c.sort_order, c.created_at, c.updated_at,
        p.effective_permission,
        p.permission_source_node_id,
        p.blocked_by_node_id
    FROM drive_node c
    JOIN per_cand p ON p.cand_id = c.id
    WHERE c.parent_id = ?
)
"#;

/// 计算"访客视角下某节点是否有可见子节点"的 SQL。
///
/// **不能用一条 `EXISTS` + 祖先链 CTE 单独算** —— 原因与 [`CTE_PERMISSION_EDGES`]
/// 的坑完全一样：把兄弟节点放进同一条祖先链会让一个分支的 `private` 传染给所有兄弟。
///
/// 正确做法是"算出该目录在访客视角下的**可见子节点集合**，再判断是否非空"。
///
/// 用一条递归 CTE 从**整棵树**出发，算出每个节点的"访客可见性"，
/// 再用 `EXISTS` 判断有没有可见子节点。
///
/// 这条 SQL 是**不带剪枝**的 —— 后台树用真实存在性。
/// 访客侧用 [`SQL_VISIBLE_HAS_CHILDREN`]。
pub const SQL_HAS_CHILDREN: &str = r#"
SELECT EXISTS(
    SELECT 1 FROM drive_node c
    WHERE c.parent_id = ?
) AS has_children
"#;

/// 访客视角下的 `has_children`。
///
/// 从整棵树算出每个节点的有效权限，再判断有没有**可见**的子节点。
///
/// 关键点：`visible` 的判定是"路径上无 private 祖先"，
/// 用一个自顶向下的递归 CTE 一次算完整棵树 —— 比逐节点上溯高效，
/// 也避免了兄弟节点互相污染的问题。
pub const SQL_VISIBLE_HAS_CHILDREN: &str = r#"
WITH RECURSIVE
-- 从根开始自顶向下展开，每行带上"到目前为止路径上有没有 private"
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
SELECT EXISTS(
    SELECT 1 FROM drive_node c
    JOIN walk w ON c.id = w.id
    WHERE c.parent_id = ? AND w.blocked = 0
) AS has_children
"#;

/// 单节点的权限计算 SQL（下溯：自己 → 父 → 祖父）。
///
/// 与 [`CTE_PERMISSION_EDGES`] 的上溯算法**必须给出相同的结果** ——
/// 集成测试里有交叉验证。
///
/// `chain` 的 `depth` 语义：0 = 节点自身，1 = 直接父节点，2 = 祖父……
/// 因此"最近的祖先"是 **depth 最小**的那个，`ORDER BY depth ASC`。
/// 写成 `DESC` 会取到最远的祖先 —— 表现为"继承自根目录"而不是"继承自父目录"。
pub const SQL_SINGLE_PERMISSION: &str = r#"
WITH RECURSIVE chain(id, parent_id, permission, depth) AS (
    SELECT id, parent_id, permission, 0
    FROM drive_node WHERE id = ?
    UNION ALL
    SELECT p.id, p.parent_id, p.permission, c.depth + 1
    FROM chain c JOIN drive_node p ON p.id = c.parent_id
)
SELECT
    n.id, n.parent_id, n.name, n.kind, n.path, n.size, n.mime,
    n.permission, n.sort_order, n.created_at, n.updated_at,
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
FROM drive_node n
WHERE n.id = ?
"#;

/// 节点列清单。`find_root` 用。
///
/// ⚠️ **不带 WHERE 子句** —— 按 ID 取用 `NODE_COLUMNS_BY_ID`，
/// 按路径取用 `NODE_COLUMNS_BY_PATH`。共用一个常量再拼 WHERE
/// 很容易拼错（少了 WHERE 就变成"全表第一行"）。
pub const NODE_COLUMNS: &str = "SELECT id, parent_id, name, kind, path, size, mime, \
                           permission, sort_order, created_at, updated_at FROM drive_node";

/// 按 ID 取节点。**必须带 WHERE** —— 漏掉就会返回全表第一行（根节点）。
pub const NODE_COLUMNS_BY_ID: &str = "SELECT id, parent_id, name, kind, path, size, mime, \
                           permission, sort_order, created_at, updated_at FROM drive_node \
                           WHERE id = ?";

/// 按路径取节点。
pub const NODE_COLUMNS_BY_PATH: &str = "SELECT id, parent_id, name, kind, path, size, mime, \
                           permission, sort_order, created_at, updated_at FROM drive_node \
                           WHERE path = ?";
