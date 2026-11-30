//! 博客仓储层的公共工具。
//!
//! 主要是**标签筛选条件的 SQL 片段构造** —— 这是访客列表、后台列表、
//! 检索三条路径共用的部分，也是最容易写错的地方。
//!
//! ⚠️ **AND 模式的写法**：每个标签一条独立的 `EXISTS` 子句，
//! **不能**写成 `EXISTS (... tag_id IN (A, B))` —— 后者的语义是
//! "有一个标签在列表里"，是 OR 不是 AND。
//!
//! 判据：拿一个"只带 A 标签"的文章测，它**不能**出现在 AND 模式的结果里。

use sqlx::{Row, Sqlite, SqlitePool};

use crate::models::blog::{ArticleId, TagId, TagMatchMode};

/// 按 slug 列表查标签 ID。
///
/// **先查 ID 再用 ID 匹配** —— 不要在 `EXISTS` 里 JOIN `tag` 表按 slug 匹配：
/// AND 模式要重复 JOIN 多次，`QueryBuilder` 拼起来更啰嗦。
///
/// 返回的 ID 列表**去重并保持稳定顺序** —— 顺序影响生成 SQL 的形状，
/// 但不影响结果集。
pub async fn tag_ids_by_slugs(pool: &SqlitePool, slugs: &[String]) -> Vec<TagId> {
    if slugs.is_empty() {
        return Vec::new();
    }

    let mut builder = sqlx::QueryBuilder::<Sqlite>::new("SELECT id FROM tag WHERE slug IN (");
    let mut separated = builder.separated(", ");
    for slug in slugs {
        separated.push_bind(slug);
    }
    builder.push(") ORDER BY id");

    let rows = builder.build().fetch_all(pool).await.unwrap_or_default();

    let mut seen = std::collections::HashSet::new();
    let mut ids = Vec::with_capacity(rows.len());
    for row in rows {
        if let Ok(id) = row.try_get::<i64, _>("id") {
            if seen.insert(id) {
                ids.push(id);
            }
        }
    }
    ids
}

/// 按 ID 列表查标签。
pub async fn tags_by_ids(pool: &SqlitePool, ids: &[TagId]) -> Vec<crate::models::blog::Tag> {
    if ids.is_empty() {
        return Vec::new();
    }

    let mut builder = sqlx::QueryBuilder::<Sqlite>::new(
        "SELECT id, name, slug, color, created_at, updated_at FROM tag WHERE id IN (",
    );
    let mut separated = builder.separated(", ");
    for id in ids {
        separated.push_bind(id);
    }
    builder.push(") ORDER BY name ASC, id ASC");

    let rows = match builder.build().fetch_all(pool).await {
        Ok(rows) => rows,
        Err(e) => {
            tracing::warn!(error = %e, "读取标签失败");
            return Vec::new();
        }
    };

    rows.iter().filter_map(|r| super::map_tag(r).ok()).collect()
}

/// 取一篇文章绑定的标签。按 `tag.name` 升序（契约访客侧 §2.1）。
///
/// 多对多关系无序 —— 选一个稳定顺序是为了让前端渲染结果可预测，
/// 也让分页测试的断言稳定。
pub async fn tags_for_articles(
    pool: &SqlitePool,
    article_ids: &[ArticleId],
) -> Vec<(ArticleId, Vec<crate::models::blog::Tag>)> {
    if article_ids.is_empty() {
        return Vec::new();
    }

    let mut builder = sqlx::QueryBuilder::<Sqlite>::new(
        "SELECT at.post_id AS article_id, t.id, t.name, t.slug, t.color, t.created_at, t.updated_at \
         FROM article_tag at JOIN tag t ON t.id = at.tag_id WHERE at.post_id IN (",
    );
    let mut separated = builder.separated(", ");
    for id in article_ids {
        separated.push_bind(id);
    }
    builder.push(") ORDER BY t.name ASC, t.id ASC");

    let rows = match builder.build().fetch_all(pool).await {
        Ok(rows) => rows,
        Err(e) => {
            tracing::warn!(error = %e, "读取文章标签失败");
            return Vec::new();
        }
    };

    // 按文章 ID 分组，保持传入的文章顺序。
    let mut grouped: Vec<(ArticleId, Vec<crate::models::blog::Tag>)> =
        article_ids.iter().map(|id| (*id, Vec::new())).collect();
    let index: std::collections::HashMap<ArticleId, usize> = grouped
        .iter()
        .enumerate()
        .map(|(i, (id, _))| (*id, i))
        .collect();

    for row in rows {
        let article_id = match row.try_get::<i64, _>("article_id") {
            Ok(v) => v,
            Err(_) => continue,
        };
        let Some(pos) = index.get(&article_id) else {
            continue;
        };
        if let Ok(tag) = super::map_tag(&row) {
            grouped[*pos].1.push(tag);
        }
    }

    grouped
}

/// 把标签筛选条件追加到查询构造器。
///
/// `tag_ids` 为空时**不追加任何条件** —— 不传标签筛选与传空集不一样。
///
/// `tag_ids` 里含不存在的标签 ID 时：
/// - AND 模式 → 结果为空（该标签视为无匹配）
/// - OR 模式 → 该标签不贡献任何匹配条件
///
/// ⚠️ **用 `push_bind` 而不是拼字符串** —— 参数化查询是硬要求。
/// 值本身是 `i64`（`Copy`），所以借用周期不会拖长 builder 的生命周期。
pub fn push_tag_filter<'q>(
    builder: &mut sqlx::QueryBuilder<'q, Sqlite>,
    tag_ids: &[TagId],
    mode: TagMatchMode,
) {
    if tag_ids.is_empty() {
        return;
    }

    match mode {
        // OR 模式：任一标签命中即可 —— 一条 `IN` 子句。
        TagMatchMode::Or => {
            builder.push(" AND EXISTS (SELECT 1 FROM article_tag at WHERE at.post_id = a.id AND at.tag_id IN (");
            let mut separated = builder.separated(", ");
            for id in tag_ids {
                separated.push_bind(*id);
            }
            builder.push("))");
        }
        // AND 模式：每个标签一条独立 `EXISTS` 子句。
        // ⚠️ 写成 `IN (...)` 就变成 OR 了 —— 详见模块注释。
        TagMatchMode::And => {
            for id in tag_ids {
                builder.push(" AND EXISTS (SELECT 1 FROM article_tag at WHERE at.post_id = a.id AND at.tag_id = ");
                builder.push_bind(*id);
                builder.push(")");
            }
        }
    }
}

/// LIKE 模式的关键字转义。
///
/// 用户输入的 `%` 和 `_` 会被 `LIKE` 当通配符 ——
/// 不转义的话管理员搜 "100%" 会匹配到一切，搜索功能直接失效。
///
/// ⚠️ **只给 LIKE 路径用** —— FTS5 用自己的语法，不做 LIKE 通配符转义。
pub fn escape_like(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '%' => out.push_str("\\%"),
            '_' => out.push_str("\\_"),
            _ => out.push(ch),
        }
    }
    out
}

/// 构造 LIKE 匹配模式。转义 + 两端加 `%`。
pub fn like_pattern(value: &str) -> String {
    format!("%{}%", escape_like(value))
}

/// 构造 FTS5 的 MATCH 查询串。
///
/// 关键词按空白切成多个词，每个词用双引号包起来并转义内部的双引号，
/// 再用 AND 连接（需求 §3.6：多个关键词是 AND 关系）。
///
/// 用双引号包起来的作用：FTS5 的 `MATCH` 语法里 `AND` / `OR` / `NEAR` /
/// `-` / `*` / `"` 是操作符，用户输入的 `foo OR bar` 会被改写查询语义。
/// 引号内的内容按**短语**处理，不会解析操作符。
///
/// ⚠️ 参数绑定本身是安全的（SQLite 把绑定的字符串当引号内短语），
/// 但显式加引号能保证多关键词的 AND 语义，所以这里在应用层构造。
pub fn fts_query(keywords: &[String]) -> String {
    keywords
        .iter()
        .filter(|k| !k.trim().is_empty())
        .map(|k| format!("\"{}\"", k.trim().replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(" AND ")
}

/// 把关键词按空白切分。
///
/// FTS5 模式下按词切；LIKE 模式下也按词切 —— 每个词一个 `LIKE` 条件，
/// 与 FTS5 的 AND 语义一致。
pub fn split_keywords(keyword: &str) -> Vec<String> {
    keyword
        .split_whitespace()
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// 标签集合的同步（数据模型 §4.4）。
///
/// **差集计算**：先删掉不在新集合里的，再插进新集合里缺的。
///
/// 用 `INSERT OR IGNORE` 是关键 —— 联合主键已有唯一约束，
/// `OR IGNORE` 让"已存在的关联"被静默跳过而不是报错。
///
/// ⚠️ **空集合要特判** —— SQLite 的 `NOT IN ()` 语法有问题，
/// 空集合时直接 `DELETE FROM article_tag WHERE post_id = ?`。
pub async fn sync_article_tags(
    pool: &SqlitePool,
    article_id: ArticleId,
    tag_ids: &[TagId],
) -> crate::error::AppResult<()> {
    let mut tx = pool.begin().await?;

    if tag_ids.is_empty() {
        sqlx::query("DELETE FROM article_tag WHERE post_id = ?")
            .bind(article_id)
            .execute(&mut *tx)
            .await?;
    } else {
        // ① 删掉不在新集合里的。
        let mut builder = sqlx::QueryBuilder::<Sqlite>::new(
            "DELETE FROM article_tag WHERE post_id = ",
        );
        builder.push_bind(article_id);
        builder.push(" AND tag_id NOT IN (");
        let mut separated = builder.separated(", ");
        for id in tag_ids {
            separated.push_bind(id);
        }
        builder.push(")");
        builder.build().execute(&mut *tx).await?;

        // ② 插进新集合里缺的。
        //
        // ⚠️ **`separated` 只管逗号分隔，不懂"元组"** ——
        // 在 `separated` 里连着 push 两个值会产出 `(1, 2, 1, 2)`，
        // SQLite 直接报 "4 values for 2 columns"。
        //
        // 每行自己拼一对值，逗号由循环自己加 —— 不依赖 `separated`。
        let mut builder = sqlx::QueryBuilder::<Sqlite>::new(
            "INSERT OR IGNORE INTO article_tag (post_id, tag_id) VALUES ",
        );
        for (i, id) in tag_ids.iter().enumerate() {
            if i > 0 {
                builder.push(", ");
            }
            builder.push("(");
            builder.push_bind(article_id);
            builder.push(", ");
            builder.push_bind(*id);
            builder.push(")");
        }
        builder.build().execute(&mut *tx).await?;
    }

    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_like_neutralises_wildcards() {
        assert_eq!(escape_like("100%"), "100\\%");
        assert_eq!(escape_like("a_b"), "a\\_b");
        assert_eq!(escape_like("c\\d"), "c\\\\d");
    }

    #[test]
    fn like_pattern_wraps_with_wildcards() {
        assert_eq!(like_pattern("rust"), "%rust%");
        assert_eq!(like_pattern("100%"), "%100\\%%");
    }

    #[test]
    fn fts_query_quotes_each_keyword() {
        let kw = vec!["Rust".to_string(), "异步".to_string()];
        assert_eq!(fts_query(&kw), "\"Rust\" AND \"异步\"");
    }

    #[test]
    fn fts_query_escapes_embedded_quotes() {
        let kw = vec!["foo\"bar".to_string()];
        assert_eq!(fts_query(&kw), "\"foo\"\"bar\"");
    }

    #[test]
    fn fts_query_neutralises_operator_like_input() {
        // 用户搜 "foo OR bar" 不能让查询语义变成"任意一个"
        let kw = vec!["foo OR bar".to_string()];
        assert_eq!(fts_query(&kw), "\"foo OR bar\"");
    }

    #[test]
    fn fts_query_skips_blank_keywords() {
        let kw = vec!["  ".to_string(), "rust".to_string()];
        assert_eq!(fts_query(&kw), "\"rust\"");
    }

    #[test]
    fn split_keywords_drops_blanks() {
        let kw = split_keywords("  Rust   异步  ");
        assert_eq!(kw, vec!["Rust".to_string(), "异步".to_string()]);
        assert!(split_keywords("   ").is_empty());
    }
}
