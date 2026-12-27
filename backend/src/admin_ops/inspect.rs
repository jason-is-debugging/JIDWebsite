//! O-08 巡检：磁盘文件与数据库节点比对，列出并可选修复不一致。
//!
//! 不一致分类：
//! - `X1` 库有盘无（幽灵节点）
//! - `X2` 盘有库无（孤儿文件）
//! - `X3` 文件大小与磁盘不符
//!
//! 修复策略：`--fix` 只删磁盘孤儿文件、更新大小不一致的记录；
//! **不自动删数据库节点**（避免误删管理员数据），X1 只报告。

use std::path::{Path, PathBuf};

use sqlx::Row;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::services::drive_storage;

/// 一条巡检差异。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discrepancy {
    pub kind: &'static str,
    pub path: String,
    pub detail: String,
}

/// 巡检报告。
#[derive(Debug, Clone, Default)]
pub struct InspectReport {
    pub x1_missing_on_disk: Vec<Discrepancy>,
    pub x2_orphan_on_disk: Vec<Discrepancy>,
    pub x3_size_mismatch: Vec<Discrepancy>,
    pub repaired: usize,
}

impl InspectReport {
    pub fn total(&self) -> usize {
        self.x1_missing_on_disk.len() + self.x2_orphan_on_disk.len() + self.x3_size_mismatch.len()
    }
}

/// 执行巡检；`fix = true` 时修复可安全自动处理的差异。
pub async fn inspect(
    pool: &sqlx::SqlitePool,
    storage_dir: &Path,
    fix: bool,
) -> AppResult<InspectReport> {
    let root = drive_storage::drive_root(storage_dir);
    let mut report = InspectReport::default();

    let rows = sqlx::query(
        "SELECT id, name, kind, path, size FROM drive_node WHERE kind = 'file' AND path != ''",
    )
    .fetch_all(pool)
    .await?;

    let mut db_paths = std::collections::HashSet::new();
    for row in &rows {
        let id: i64 = row.try_get("id")?;
        let path: String = row.try_get("path")?;
        let size: i64 = row.try_get("size")?;
        let abs = drive_storage::absolute_path(storage_dir, &path)?;
        db_paths.insert(path.clone());

        match tokio::fs::metadata(&abs).await {
            Ok(meta) if meta.is_file() => {
                let actual = meta.len() as i64;
                if actual != size {
                    report.x3_size_mismatch.push(Discrepancy {
                        kind: "X3",
                        path: path.clone(),
                        detail: format!("库记录 {size} 字节，磁盘 {actual} 字节"),
                    });
                    if fix {
                        sqlx::query("UPDATE drive_node SET size = ? WHERE id = ?")
                            .bind(actual)
                            .bind(id)
                            .execute(pool)
                            .await?;
                        report.repaired += 1;
                    }
                }
            }
            _ => {
                report.x1_missing_on_disk.push(Discrepancy {
                    kind: "X1",
                    path,
                    detail: "数据库有节点但磁盘文件缺失".to_string(),
                });
            }
        }
    }

    if root.is_dir() {
        collect_orphans(&root, &root, &db_paths, fix, &mut report).await?;
    }

    Ok(report)
}

/// 递归扫描磁盘，收集「盘有库无」的孤儿文件。
fn collect_orphans<'a>(
    root: &'a Path,
    dir: &'a Path,
    db_paths: &'a std::collections::HashSet<String>,
    fix: bool,
    report: &'a mut InspectReport,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = AppResult<()>> + Send + 'a>> {
    Box::pin(async move {
        let mut entries = tokio::fs::read_dir(dir).await.map_err(io_err)?;
        while let Some(entry) = entries.next_entry().await.map_err(io_err)? {
            let path = entry.path();
            let file_type = entry.file_type().await.map_err(io_err)?;
            if file_type.is_dir() {
                if path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with('.'))
                    .unwrap_or(false)
                {
                    // 跳过原子写留下的临时文件目录
                    continue;
                }
                collect_orphans(root, &path, db_paths, fix, report).await?;
            } else if file_type.is_file() {
                if path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with('.'))
                    .unwrap_or(false)
                {
                    continue;
                }
                let rel = path.strip_prefix(root).unwrap_or(&path);
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                if !db_paths.contains(&rel_str) {
                    report.x2_orphan_on_disk.push(Discrepancy {
                        kind: "X2",
                        path: rel_str,
                        detail: "磁盘文件在数据库中没有对应节点".to_string(),
                    });
                    if fix {
                        tokio::fs::remove_file(&path).await.map_err(io_err)?;
                        report.repaired += 1;
                    }
                }
            }
        }
        Ok(())
    })
}

/// 生成人类可读的巡检输出。
pub fn format_report(report: &InspectReport) -> String {
    let mut out = format!(
        "巡检完成：X1(库有盘无)={} X2(盘有库无)={} X3(大小不符)={} 已修复={}\n",
        report.x1_missing_on_disk.len(),
        report.x2_orphan_on_disk.len(),
        report.x3_size_mismatch.len(),
        report.repaired
    );
    for group in [
        &report.x1_missing_on_disk,
        &report.x2_orphan_on_disk,
        &report.x3_size_mismatch,
    ] {
        for d in group {
            out.push_str(&format!("[{}] {} — {}\n", d.kind, d.path, d.detail));
        }
    }
    out
}

fn io_err(e: std::io::Error) -> AppError {
    tracing::error!(error = %e, "巡检读写磁盘失败");
    AppError::business(ErrorCode::InternalError)
}

/// 供 CLI 用的路径拼接。
pub fn default_storage_dir() -> PathBuf {
    std::env::var("STORAGE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/opt/jid/storage"))
}
