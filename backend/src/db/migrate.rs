//! 数据库迁移。
//!
//! 数据库产品待定（契约 §六 B-01），而各产品的 DDL 语法有实质差异
//! （自增主键：`SERIAL` / `AUTO_INCREMENT` / `INTEGER PRIMARY KEY`）。
//! 所以迁移文件按方言分目录：
//!
//! ```text
//! migrations/
//!   postgres/  0001_init.up.sql  0001_init.down.sql
//!   sqlite/    0001_init.up.sql  0001_init.down.sql
//! ```
//!
//! 文件名遵循 SQLx 约定：`<版本号>_<描述>.up.sql` / `.down.sql`。
//! 有了 `.down.sql` 才能回滚。
//!
//! 产品确定后只保留需要的那一份，其它目录删掉。

use std::path::PathBuf;

use sqlx::migrate::Migrator;

use crate::db::Dialect;
use crate::error::{AppError, ErrorCode};

/// 按方言加载迁移并执行。
pub async fn run_migrations(pool: &sqlx::AnyPool, dialect: Dialect) -> Result<(), AppError> {
    let migrator = load_migrator(dialect).await?;

    migrator
        .run(pool)
        .await
        .map_err(|e| AppError::business_with(ErrorCode::ConfigInvalid, format!("迁移执行失败：{e}")))
}

/// 加载指定方言的迁移。
async fn load_migrator(dialect: Dialect) -> Result<Migrator, AppError> {
    let dir = match dialect {
        Dialect::Postgres => "migrations/postgres",
        Dialect::Sqlite => "migrations/sqlite",
    };

    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(dir);

    Migrator::new(path)
        .await
        .map_err(|e| {
            AppError::business_with(ErrorCode::ConfigInvalid, format!("加载迁移失败：{e}"))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_files_exist_for_both_dialects() {
        for dialect in [Dialect::Postgres, Dialect::Sqlite] {
            let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("migrations")
                .join(dialect.migration_dir());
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
    }

    #[test]
    fn both_dialects_have_the_same_tables() {
        // 两份 DDL 语法不同，但表结构必须一致
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations");
        let pg = std::fs::read_to_string(root.join("postgres/0001_init.up.sql")).unwrap();
        let lite = std::fs::read_to_string(root.join("sqlite/0001_init.up.sql")).unwrap();

        for table in [
            "admin_account",
            "admin_session",
            "site_config",
            "login_attempt",
        ] {
            assert!(pg.contains(table), "PostgreSQL 迁移缺少表 {table}");
            assert!(lite.contains(table), "SQLite 迁移缺少表 {table}");
        }
    }

    #[tokio::test]
    async fn migrator_loads_for_each_dialect() {
        assert!(load_migrator(Dialect::Postgres).await.is_ok());
        assert!(load_migrator(Dialect::Sqlite).await.is_ok());
    }

    #[tokio::test]
    async fn migrator_resolves_reversible_migrations() {
        let migrator = load_migrator(Dialect::Sqlite).await.unwrap();
        // up + down 是两个文件，但只算一个迁移版本
        assert!(!migrator.migrations.is_empty());
        assert_eq!(migrator.migrations[0].version, 1);
        // 有 .down.sql 才可回滚
        assert!(migrator.migrations[0].migration_type.is_reversible());
    }
}
