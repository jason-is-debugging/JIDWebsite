//! FTS5 全文索引的建表、触发器与降级。
//!
//! 契约：数据模型 §五。
//!
//! ⚠️ **建表与触发器在应用启动时做，不在迁移里**（数据模型 §5.5.2 / 冲突记录 B-66）。
//! sqlx 的 migrator 遇一个失败迁移会卡住整个迁移状态 —— FTS5 是 SQLite 的
//! 可选编译期扩展，某台机器的 SQLite 没启用它，迁移就会永久失败，
//! 要手工改 `_sqlx_migrations` 表才能恢复。这是生产事故级别的坑。
//!
//! 这里的每一条语句都是幂等的（`IF NOT EXISTS` + `rebuild`），
//! 每次启动执行一次的效果与执行多次相同。

use sqlx::{Row, SqlitePool};

use crate::error::AppResult;

/// 搜索模式。响应里的 `search_mode` 字段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchMode {
    /// 全文索引可用。
    Fts5,
    /// 降级模式 —— FTS5 不可用，用 `LIKE` 模糊匹配。
    Like,
}

impl SearchMode {
    pub fn as_str(self) -> &'static str {
        match self {
            SearchMode::Fts5 => "fts5",
            SearchMode::Like => "like",
        }
    }
}

/// 探测 FTS5 是否可用。
///
/// 用 `pragma_module_list` 而不是"试着建一张虚拟表" ——
/// 后者会在库里留下半成品。
///
/// ⚠️ `pragma_module_list` 是 SQLite 3.16+ 的表值函数。
/// 绑定的 SQLite 版本足够新，不用做旧版本兜底。
pub async fn probe_fts5(pool: &SqlitePool) -> bool {
    let row =
        sqlx::query("SELECT EXISTS(SELECT 1 FROM pragma_module_list WHERE name = 'fts5') AS e")
            .fetch_optional(pool)
            .await;

    match row {
        Ok(Some(r)) => r.try_get::<i64, _>("e").unwrap_or(0) > 0,
        Ok(None) => false,
        Err(e) => {
            tracing::warn!(error = %e, "探测 FTS5 可用性失败，搜索将降级到 LIKE 模式");
            false
        }
    }
}

/// 建好 FTS5 虚拟表与同步触发器。
///
/// **外部内容表模式**（`content = 'article'`）—— 正文只存一份，
/// 不存在两份正文不同步的问题（数据模型 B-69）。
///
/// 触发器**无条件重建索引**（B-70）—— 加 `WHEN` 条件漏一列就会静默不同步，
/// 正确性风险远大于性能收益。
pub async fn ensure_fts(pool: &SqlitePool) -> AppResult<()> {
    sqlx::query(
        "CREATE VIRTUAL TABLE IF NOT EXISTS article_fts USING fts5(
            title,
            summary,
            content_md,
            content = 'article',
            content_rowid = 'id'
        )",
    )
    .execute(pool)
    .await?;

    // 新增文章 → 插入索引。
    sqlx::query(
        "CREATE TRIGGER IF NOT EXISTS trg_article_fts_ai
         AFTER INSERT ON article
         BEGIN
             INSERT INTO article_fts (rowid, title, summary, content_md)
             VALUES (new.id, new.title, new.summary, new.content_md);
         END",
    )
    .execute(pool)
    .await?;

    // 更新文章 → 删除旧索引 + 插入新索引。
    //
    // ⚠️⚠️ **外部内容表模式下 `DELETE FROM article_fts WHERE rowid = ?` 是无效的** ——
    // FTS5 不允许直接删外部内容表的行：那条 `DELETE` 会"成功"，
    // 但索引里的旧内容纹丝不动。症状是改了标题之后**旧标题还能搜到**，
    // 而且不报任何错 —— 静默的数据不一致，最难查的一类问题。
    //
    // 正确做法是用 FTS5 的 `'delete'` 命令，并**把旧值原样带上**：
    // FTS5 靠旧值定位并清理倒排索引里的词条。
    //
    // 同理 `UPDATE article_fts SET ...` 也是不支持的
    // （FTS5 报 "cannot UPDATE contentless/external content fts5 table"）。
    sqlx::query(
        "CREATE TRIGGER IF NOT EXISTS trg_article_fts_au
         AFTER UPDATE ON article
         BEGIN
             INSERT INTO article_fts (article_fts, rowid, title, summary, content_md)
             VALUES ('delete', old.id, old.title, old.summary, old.content_md);
             INSERT INTO article_fts (rowid, title, summary, content_md)
             VALUES (new.id, new.title, new.summary, new.content_md);
         END",
    )
    .execute(pool)
    .await?;

    // 删除文章 → 删除索引。
    //
    // ⚠️ **同样不能用 `DELETE FROM article_fts WHERE rowid = ?`** ——
    // 理由同上，用 `'delete'` 命令并带上旧值。
    sqlx::query(
        "CREATE TRIGGER IF NOT EXISTS trg_article_fts_ad
         AFTER DELETE ON article
         BEGIN
             INSERT INTO article_fts (article_fts, rowid, title, summary, content_md)
             VALUES ('delete', old.id, old.title, old.summary, old.content_md);
         END",
    )
    .execute(pool)
    .await?;

    // 全量重建索引 —— 外部内容表的官方回填方式。
    sqlx::query("INSERT INTO article_fts (article_fts) VALUES ('rebuild')")
        .execute(pool)
        .await?;

    Ok(())
}

/// 启动时准备 FTS5。返回是否可用。
///
/// **失败不阻断启动** —— FTS5 是增强不是必需（数据模型 §5.5.2）。
/// 降级到 LIKE 模式后搜索照样能用。
pub async fn setup(pool: &SqlitePool) -> bool {
    if !probe_fts5(pool).await {
        tracing::warn!("当前 SQLite 未启用 FTS5，博客搜索将使用 LIKE 模糊匹配模式");
        return false;
    }

    match ensure_fts(pool).await {
        Ok(_) => {
            tracing::info!("FTS5 全文索引已就绪");
            true
        }
        Err(e) => {
            tracing::warn!(error = %e, "FTS5 初始化失败，博客搜索将使用 LIKE 模糊匹配模式");
            false
        }
    }
}
