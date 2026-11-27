//! 管理员密码重置命令。
//!
//! 契约 §五 之二。**语义是"重置密码"，不是"重建账号"**：
//!
//! - 账号必须存在 —— 不存在就报错退出，绝不建号。
//! - 用户名不变、`created_at` 不变。
//! - 密码哈希覆盖、会话全删、登录失败记录清空。
//!
//! 这是运维命令行工具，**没有 HTTP 接口可以调用它** ——
//! 只有拿到服务器 shell 权限的人才能用，这是刻意的。

use std::io::Read;
use std::process::ExitCode;

use jid_backend::config::Config;
use jid_backend::error::AppError;
use jid_backend::services::crypto;
use jid_backend::services::validation;

/// 退出码。契约 §五 之二「退出码」表。
mod exit_code {
    /// 成功（含 `--dry-run` 的检查通过）。
    pub const SUCCESS: u8 = 0;
    /// 内部错误（数据库连接失败等）。
    pub const INTERNAL: u8 = 1;
    /// 参数错误（缺参数、参数互斥、非交互环境缺 `--yes`）。
    pub const USAGE: u8 = 2;
    /// 状态错误（账号不存在、尚无账号、账号不唯一）。
    pub const STATE: u8 = 3;
    /// 密码强度校验失败。
    pub const PASSWORD: u8 = 4;
}

/// 解析后的参数。
#[derive(Debug, Default)]
struct Args {
    username: Option<String>,
    new_password: Option<String>,
    new_password_stdin: bool,
    yes: bool,
    dry_run: bool,
}

fn main() -> ExitCode {
    init_tracing();

    match run() {
        Ok(()) => ExitCode::from(exit_code::SUCCESS),
        Err(Failure::Usage(msg)) => {
            eprintln!("[reset-admin] {msg}");
            eprintln!("[reset-admin] 未做任何修改");
            ExitCode::from(exit_code::USAGE)
        }
        Err(Failure::State(msg)) => {
            eprintln!("[reset-admin] {msg}");
            eprintln!("[reset-admin] 未做任何修改");
            ExitCode::from(exit_code::STATE)
        }
        Err(Failure::Password(msg)) => {
            eprintln!("[reset-admin] 密码强度校验失败：{msg}");
            eprintln!("[reset-admin] 未做任何修改");
            ExitCode::from(exit_code::PASSWORD)
        }
        Err(Failure::Internal(msg)) => {
            eprintln!("[reset-admin] {msg}");
            ExitCode::from(exit_code::INTERNAL)
        }
    }
}

/// 命令失败。分成几类是为了映射到不同的退出码。
enum Failure {
    Usage(String),
    State(String),
    Password(String),
    Internal(String),
}

impl From<AppError> for Failure {
    fn from(e: AppError) -> Self {
        Failure::Internal(e.to_string())
    }
}

impl From<sqlx::Error> for Failure {
    fn from(e: sqlx::Error) -> Self {
        Failure::Internal(format!("数据库错误：{e}"))
    }
}

/// 跑一次重置流程。
fn run() -> Result<(), Failure> {
    let args = parse_args(std::env::args().skip(1))?;

    // 密码强度校验必须在进事务前完成 —— 失败时不改任何数据。
    let password = read_password(&args)?;
    validate_password_strength(&password)?;

    // 连接数据库。
    let config = Config::from_env().map_err(|e| Failure::Internal(e.to_string()))?;

    let runtime = tokio::runtime::Runtime::new()
        .map_err(|e| Failure::Internal(format!("创建异步运行时失败：{e}")))?;

    runtime.block_on(async {
        let pool = jid_backend::db::build_pool(&config.database).await?;
        jid_backend::db::migrate::run_migrations(
            &pool,
            jid_backend::db::detect_dialect(&config.database.url)?,
        )
        .await?;

        let target = find_target_account(&pool, args.username.as_deref()).await?;
        let session_count = count_sessions(&pool, target.id).await?;

        if args.dry_run {
            println!(
                "[reset-admin] [dry-run] 将重置管理员账号 '{}' 的密码",
                target.username
            );
            println!("[reset-admin] [dry-run] 将注销该账号的 {session_count} 个登录会话");
            println!("[reset-admin] [dry-run] 未做任何修改");
            return Ok(());
        }

        // 交互确认。非交互环境（CI / 脚本）必须显式加 --yes。
        if !args.yes && !confirm(&target.username)? {
            return Err(Failure::Usage(
                "未确认，操作已取消。非交互环境请加 --yes".to_string(),
            ));
        }

        // 哈希放在事务外 —— Argon2id 比较慢，事务里等锁不合适。
        let hash = crypto::hash_password(&password)?;

        reset_password(&pool, target.id, &target.username, &hash).await?;

        println!(
            "[reset-admin] 已重置管理员账号 '{}' 的密码",
            target.username
        );
        println!("[reset-admin] 已注销该账号的 {session_count} 个登录会话");
        println!("[reset-admin] 请使用新密码重新登录");

        Ok(())
    })
}

/// 解析命令行参数。
fn parse_args<I: Iterator<Item = String>>(args: I) -> Result<Args, Failure> {
    let mut parsed = Args::default();
    let mut iter = args.peekable();

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--username" => {
                let value = iter
                    .next()
                    .ok_or_else(|| Failure::Usage("--username 需要一个值".to_string()))?;
                parsed.username = Some(value);
            }
            "--new-password" => {
                let value = iter
                    .next()
                    .ok_or_else(|| Failure::Usage("--new-password 需要一个值".to_string()))?;
                parsed.new_password = Some(value);
            }
            "--new-password-stdin" => parsed.new_password_stdin = true,
            "--yes" | "-y" => parsed.yes = true,
            "--dry-run" => parsed.dry_run = true,
            "--help" | "-h" => {
                print_usage();
                std::process::exit(i32::from(exit_code::SUCCESS));
            }
            other => {
                return Err(Failure::Usage(format!("未知参数：{other}")));
            }
        }
    }

    // 互斥与必填规则。
    match (&parsed.new_password, parsed.new_password_stdin) {
        (Some(_), true) => {
            return Err(Failure::Usage(
                "--new-password 与 --new-password-stdin 不能同时使用".to_string(),
            ));
        }
        (None, false) => {
            return Err(Failure::Usage(
                "必须提供 --new-password 或 --new-password-stdin".to_string(),
            ));
        }
        _ => {}
    }

    Ok(parsed)
}

/// 读取新密码。
///
/// `--new-password-stdin` 从标准输入读，去掉末尾换行。
fn read_password(args: &Args) -> Result<String, Failure> {
    if let Some(pwd) = &args.new_password {
        return Ok(pwd.clone());
    }

    let mut buffer = String::new();
    std::io::stdin()
        .read_to_string(&mut buffer)
        .map_err(|e| Failure::Usage(format!("读取标准输入失败：{e}")))?;

    Ok(buffer.trim_end_matches(['\r', '\n']).to_string())
}

/// 校验密码强度。规则与网页初始化完全一致（复用同一个函数）。
fn validate_password_strength(password: &str) -> Result<(), Failure> {
    validation::validate_password(password).map_err(|e| Failure::Password(e.to_string()))
}

/// 找到要重置的账号。
///
/// - 0 行 → 站点尚未初始化。
/// - 1 行 → 用它。
/// - \>1 行 → 要求显式传 `--username`。
async fn find_target_account(
    pool: &sqlx::AnyPool,
    username: Option<&str>,
) -> Result<AccountRow, Failure> {
    let all = list_accounts(pool).await?;

    if all.is_empty() {
        return Err(Failure::State(
            "站点尚未初始化，请使用网页初始化流程".to_string(),
        ));
    }

    if let Some(name) = username {
        return all
            .into_iter()
            .find(|a| a.username == name)
            .ok_or_else(|| Failure::State(format!("找不到管理员账号 '{name}'")));
    }

    if all.len() > 1 {
        return Err(Failure::State(
            "存在多个管理员账号，请用 --username 指定".to_string(),
        ));
    }

    Ok(all.into_iter().next().expect("已确认非空"))
}

/// 账号行。
struct AccountRow {
    id: i64,
    username: String,
}

/// 列出全部管理员账号。
async fn list_accounts(pool: &sqlx::AnyPool) -> Result<Vec<AccountRow>, Failure> {
    use sqlx::Row;

    let rows = sqlx::query("SELECT id, username FROM admin_account ORDER BY id")
        .fetch_all(pool)
        .await?;

    Ok(rows
        .into_iter()
        .map(|r| AccountRow {
            id: r.get::<i64, _>("id"),
            username: r.get::<String, _>("username"),
        })
        .collect())
}

/// 数一下该账号有多少个会话。
async fn count_sessions(pool: &sqlx::AnyPool, admin_id: i64) -> Result<u64, Failure> {
    use sqlx::Row;

    let row = sqlx::query("SELECT COUNT(*) AS cnt FROM admin_session WHERE admin_id = ?")
        .bind(admin_id)
        .fetch_one(pool)
        .await?;

    Ok(row.get::<i64, _>("cnt") as u64)
}

/// 执行重置：改哈希 + 删会话 + 清失败记录，在一个事务里。
async fn reset_password(
    pool: &sqlx::AnyPool,
    admin_id: i64,
    username: &str,
    hash: &str,
) -> Result<(), Failure> {
    let mut tx = pool.begin().await?;

    sqlx::query("UPDATE admin_account SET password_hash = ?, updated_at = ? WHERE id = ?")
        .bind(hash)
        .bind(jid_backend::db::time::format_timestamp(chrono::Utc::now()))
        .bind(admin_id)
        .execute(&mut *tx)
        .await?;

    sqlx::query("DELETE FROM admin_session WHERE admin_id = ?")
        .bind(admin_id)
        .execute(&mut *tx)
        .await?;

    sqlx::query("DELETE FROM login_attempt WHERE username = ?")
        .bind(username)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    // 审计日志：不记密码，只记账号名。
    tracing::info!(username = %username, "已重置管理员密码");

    Ok(())
}

/// 交互确认。
fn confirm(username: &str) -> Result<bool, Failure> {
    use std::io::Write;

    print!(
        "即将重置管理员 {username} 的密码，此操作会注销该账号的所有登录会话。确认？(y/N) "
    );
    std::io::stdout()
        .flush()
        .map_err(|e| Failure::Internal(format!("刷新标准输出失败：{e}")))?;

    let mut answer = String::new();
    std::io::stdin()
        .read_to_string(&mut answer)
        .map_err(|e| Failure::Usage(format!("读取标准输入失败：{e}")))?;

    Ok(matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}

/// 打印用法。
fn print_usage() {
    println!(
        "用法：reset-admin [参数]\n\
         \n\
         选项：\n\
         \x20 --username <name>          要重置的账号名。省略时使用库中唯一的账号\n\
         \x20 --new-password <pwd>        新的明文密码（不推荐：会进入 shell 历史）\n\
         \x20 --new-password-stdin        从标准输入读取新密码（推荐）\n\
         \x20 --yes, -y                   跳过交互确认。非交互环境必须加\n\
         \x20 --dry-run                   只做检查不改数据\n\
         \x20 --help, -h                  显示本帮助"
    );
}

/// 初始化日志。
fn init_tracing() {
    use tracing_subscriber::{fmt, prelude::*, EnvFilter};

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::registry()
        .with(fmt::layer().with_target(true))
        .with(filter)
        .init();
}
