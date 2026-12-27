//! O-08 巡检工具：比对磁盘文件与数据库节点。
//!
//! 用法：
//!   cargo run --bin jid-inspect -- [--fix]
//!
//! 默认只读报告；`--fix` 会删除磁盘孤儿文件并同步文件大小。

use std::path::PathBuf;

use jid_backend::admin_ops::inspect;
use jid_backend::config::Config;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let fix = std::env::args().skip(1).any(|arg| arg == "--fix");
    let config = Config::from_env()?;
    let pool = jid_backend::db::build_pool(&config.database).await?;

    let storage_dir: PathBuf = config.storage_dir.clone();
    let report = inspect::inspect(&pool, &storage_dir, fix).await?;
    print!("{}", inspect::format_report(&report));

    // 有未修复的差异时返回非零，方便定时任务告警。
    if report.total() > report.repaired {
        std::process::exit(3);
    }
    Ok(())
}
