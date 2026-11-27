//! 数据库迁移。
//!
//! **只用 SQLite**（契约 §六 B-01），所以迁移文件只放一份：
//!
//! ```text
//! migrations/sqlite/  0001_init.up.sql  0001_init.down.sql  ...
//! ```
//!
//! 文件名遵循 SQLx 约定：`<版本号>_<描述>.up.sql` / `.down.sql`。
//! 有了 `.down.sql` 才能回滚。
//!
//! **迁移内嵌进二进制**（`sqlx::migrate!` 宏）：宏在**编译期**读取迁移目录，
//! 把 SQL 嵌进产物。运行时不需要文件系统里的 `migrations/` ——
//! 部署时只要一个二进制就够了，不用把 SQL 文件一起传上去。

use sqlx::migrate::Migrator;

use crate::error::{AppError, ErrorCode};

/// 内嵌的 SQLite 迁移。
///
/// 宏路径相对于 `Cargo.toml` 所在目录。`migrate!` 是编译期宏，不能有运行时参数。
static MIGRATOR: Migrator = sqlx::migrate!("./migrations/sqlite");

/// 执行迁移。
pub async fn run_migrations(pool: &sqlx::SqlitePool) -> Result<(), AppError> {
    MIGRATOR
        .run(pool)
        .await
        .map_err(|e| AppError::business_with(ErrorCode::ConfigInvalid, format!("迁移执行失败：{e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// 迁移文件必须在，两个方向都有。
    #[test]
    fn migration_files_exist_for_sqlite() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations/sqlite");

        assert!(
            dir.join("0001_init.up.sql").exists(),
            "缺少迁移文件：{}",
            dir.display()
        );
        assert!(
            dir.join("0001_init.down.sql").exists(),
            "缺少回滚文件：{}",
            dir.display()
        );
    }

    #[test]
    fn initial_migration_creates_all_tables() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations/sqlite");
        let ddl = std::fs::read_to_string(root.join("0001_init.up.sql")).unwrap();

        for table in [
            "admin_account",
            "admin_session",
            "site_config",
            "login_attempt",
        ] {
            assert!(ddl.contains(table), "SQLite 迁移缺少表 {table}");
        }
    }

    #[tokio::test]
    async fn migrator_resolves_reversible_migrations() {
        // up + down 是两个文件，但只算一个迁移版本
        assert!(!MIGRATOR.migrations.is_empty());
        assert_eq!(MIGRATOR.migrations[0].version, 1);
        // 有 .down.sql 才可回滚
        assert!(MIGRATOR.migrations[0].migration_type.is_reversible());
    }

    #[test]
    fn site_config_columns_use_contract_length_limits() {
        // 契约 §1.9 / §2.3：slogan ≤ 60、seo_description ≤ 160。
        // 表结构的长度必须与校验阈值一致，否则数据库会先于应用层报错。
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations/sqlite");
        let ddl = std::fs::read_to_string(root.join("0001_init.up.sql")).unwrap();

        assert!(
            has_column_type(&ddl, "slogan", "VARCHAR(60)"),
            "迁移的 slogan 长度应当是 VARCHAR(60)"
        );
        assert!(
            has_column_type(&ddl, "seo_description", "VARCHAR(160)"),
            "迁移的 seo_description 长度应当是 VARCHAR(160)"
        );
    }

    #[test]
    fn admin_account_has_a_single_row_guarantee() {
        // "管理员只有一个，且只能建一次"必须在数据库层有保证：
        // 只靠 UNIQUE(username) 挡不住并发下不同用户名的多个插入。
        // 做法是常量列 singleton + 唯一索引，等价于"这张表最多一行"。
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations/sqlite");
        let ddl = std::fs::read_to_string(root.join("0002_single_admin.up.sql")).unwrap();

        assert!(
            ddl.contains("ADD COLUMN singleton"),
            "迁移缺少 singleton 列"
        );
        assert!(
            ddl.contains("CREATE UNIQUE INDEX uq_admin_account_singleton"),
            "迁移缺少 singleton 唯一索引"
        );
    }

    /// SQLite 没有原生时间类型，时间列必须是 TEXT 存 ISO 8601 字符串。
    ///
    /// 这一条如果漂移成 TIMESTAMP，SQLite 会按 NUMERIC 亲和性存，
    /// 读出来就不是 ISO 字符串了，字符串排序也不再等于时间排序。
    #[test]
    fn timestamp_columns_are_stored_as_text() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations/sqlite");
        let ddl = std::fs::read_to_string(root.join("0001_init.up.sql")).unwrap();

        for column in [
            "created_at",
            "updated_at",
            "expires_at",
            "last_used_at",
            "published_at",
        ] {
            assert!(
                has_column_type(&ddl, column, "VARCHAR"),
                "{column} 应当是 VARCHAR（SQLite 用 TEXT 存 ISO 8601 字符串）"
            );
        }
    }

    /// SQLite 没有原生布尔类型，布尔列必须是 INTEGER 0/1。
    ///
    /// 这一条如果漂移成 BOOLEAN，读出来的值会变成 1/0 漏到 JSON 响应里。
    #[test]
    fn boolean_columns_are_stored_as_integer() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations/sqlite");
        let ddl = std::fs::read_to_string(root.join("0001_init.up.sql")).unwrap();

        for column in ["home_show_blog", "home_show_drive", "succeeded"] {
            assert!(
                has_column_type(&ddl, column, "INTEGER"),
                "{column} 应当是 INTEGER（SQLite 用 0/1 存布尔）"
            );
        }
    }

    /// 自增主键必须是 `INTEGER PRIMARY KEY AUTOINCREMENT`。
    #[test]
    fn primary_keys_use_sqlite_autoincrement() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations/sqlite");
        let ddl = std::fs::read_to_string(root.join("0001_init.up.sql")).unwrap();

        assert!(
            ddl.contains("INTEGER PRIMARY KEY AUTOINCREMENT"),
            "自增主键应当用 INTEGER PRIMARY KEY AUTOINCREMENT"
        );
    }

    /// 判断某列在 DDL 里的类型。
    ///
    /// 只比类型、不比列宽 —— 各表的列宽对齐方式不同（`created_at    VARCHAR` 与
    /// `created_at VARCHAR` 都有），按固定空格数匹配会误报。
    fn has_column_type(ddl: &str, column: &str, ty: &str) -> bool {
        ddl.lines().any(|line| {
            let line = line.trim();
            let Some(rest) = line.strip_prefix(column) else {
                return false;
            };
            let rest = rest.trim_start();
            rest.starts_with(ty)
        })
    }
}
