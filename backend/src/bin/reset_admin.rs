//! 管理员账号运维命令。
//!
//! 契约 §五 之二。**没有 HTTP 接口可以调用它** ——
//! 只有拿到服务器 shell 权限的人才能用，这是刻意的。
//!
//! 三种模式：
//!
//! | 模式 | 参数 | 语义 |
//! | --- | --- | --- |
//! | 重置密码 | `--new-password` / `--new-password-stdin` | 改密码哈希 + 注销会话 + 清失败记录。用户名不变 |
//! | 改名 | `--username` + `--new-username` | 改用户名（可与改密码同时） |
//! | 清除账号 | `--clear` | 删掉管理员账号，站点回到「未初始化」，可重新走网页初始化 |
//!
//! ## 为什么「已初始化」不是一个可翻转的开关位
//!
//! 站点是否已初始化，判据是**数据库里有没有管理员账号**这个客观事实。
//! 布尔开关位会与真实数据脱节 —— 有人手动删了账号但忘了复位开关，
//! 站点就会永远显示「已初始化」，而实际上没人能登录。
//!
//! 所以本工具提供的是「清除账号」这个动作，而不是「翻转开关」。

use std::io::Read;
use std::process::ExitCode;

use jid_backend::admin_ops::args::{self, Action, Args, Failure};
use jid_backend::admin_ops::db_ops::{self, AccountRow};
use jid_backend::config::Config;
use jid_backend::services::crypto;

fn main() -> ExitCode {
    init_tracing();

    match run() {
        Ok(()) => ExitCode::from(args::exit_code::SUCCESS),
        Err(Failure::Usage(msg)) => {
            eprintln!("[reset-admin] {msg}");
            eprintln!("[reset-admin] 未做任何修改");
            ExitCode::from(args::exit_code::USAGE)
        }
        Err(Failure::State(msg)) => {
            eprintln!("[reset-admin] {msg}");
            eprintln!("[reset-admin] 未做任何修改");
            ExitCode::from(args::exit_code::STATE)
        }
        Err(Failure::Password(msg)) => {
            eprintln!("[reset-admin] 密码强度校验失败：{msg}");
            eprintln!("[reset-admin] 未做任何修改");
            ExitCode::from(args::exit_code::PASSWORD)
        }
        Err(Failure::Internal(msg)) => {
            eprintln!("[reset-admin] {msg}");
            ExitCode::from(args::exit_code::INTERNAL)
        }
    }
}

/// 跑一次运维流程。
fn run() -> Result<(), Failure> {
    let args = args::parse_args(std::env::args().skip(1))?;

    if args.help {
        print_usage();
        return Ok(());
    }

    // 连接数据库。参数错误要在连库之前暴露 —— 运维传错参数时
    // 不该先建立连接再报错。
    let config = Config::from_env().map_err(|e| Failure::Internal(e.to_string()))?;

    let runtime = tokio::runtime::Runtime::new()
        .map_err(|e| Failure::Internal(format!("创建异步运行时失败：{e}")))?;

    runtime.block_on(async {
        let pool = jid_backend::db::build_pool(&config.database).await?;
        jid_backend::db::migrate::run_migrations(&pool).await?;

        match args.action() {
            Action::Clear => run_clear(&pool, &args).await,
            Action::UpdatePassword { new_username } => {
                run_update(&pool, &args, new_username.as_deref()).await
            }
        }
    })
}

/// 重置密码（可选同时改名）。
async fn run_update(
    pool: &sqlx::SqlitePool,
    args: &Args,
    new_username: Option<&str>,
) -> Result<(), Failure> {
    // 密码强度校验必须在进事务前完成 —— 失败时不改任何数据。
    let password = read_password(args)?;
    jid_backend::services::validation::validate_password(&password)
        .map_err(|e| Failure::Password(e.to_string()))?;

    // 新用户名走与网页初始化完全相同的校验 —— 运维改的名字和
    // 网页建号时的名字必须是同一套标准。
    if let Some(name) = new_username {
        args::validate_new_username(name)?;
    }

    let target = find_target_account(pool, args.username.as_deref()).await?;
    let session_count = db_ops::count_sessions(pool, target.id).await?;

    if args.dry_run {
        print_update_plan(&target, new_username, session_count);
        println!("[reset-admin] [dry-run] 未做任何修改");
        return Ok(());
    }

    // 交互确认。非交互环境（CI / 脚本）必须显式加 --yes。
    if !args.yes && !confirm_update(&target.username, new_username)? {
        return Err(Failure::Usage(
            "未确认，操作已取消。非交互环境请加 --yes".to_string(),
        ));
    }

    // 哈希放在事务外 —— Argon2id 比较慢，事务里等锁不合适。
    let hash = crypto::hash_password(&password)?;

    db_ops::update_account(pool, &target, &hash, new_username).await?;

    match new_username {
        Some(name) => {
            println!(
                "[reset-admin] 已将管理员账号 '{}' 改名为 '{name}' 并重置密码",
                target.username
            );
        }
        None => {
            println!(
                "[reset-admin] 已重置管理员账号 '{}' 的密码",
                target.username
            );
        }
    }
    println!("[reset-admin] 已注销该账号的 {session_count} 个登录会话");
    println!("[reset-admin] 请使用新凭据重新登录");

    Ok(())
}

/// 清除管理员账号，让站点回到「未初始化」。
async fn run_clear(pool: &sqlx::SqlitePool, args: &Args) -> Result<(), Failure> {
    let target = find_target_account(pool, args.username.as_deref()).await?;
    let session_count = db_ops::count_sessions(pool, target.id).await?;
    let attempt_count = db_ops::count_login_attempts(pool, &target.username).await?;

    if args.dry_run {
        println!(
            "[reset-admin] [dry-run] 将清除管理员账号 '{}'",
            target.username
        );
        println!("[reset-admin] [dry-run] 将注销该账号的 {session_count} 个登录会话");
        println!("[reset-admin] [dry-run] 将清除该账号的 {attempt_count} 条登录失败记录");
        println!("[reset-admin] [dry-run] 站点配置会保留（site_config 与管理员账号无关联）");
        println!("[reset-admin] [dry-run] 未做任何修改");
        return Ok(());
    }

    if !args.yes && !confirm_clear(&target.username)? {
        return Err(Failure::Usage(
            "未确认，操作已取消。非交互环境请加 --yes".to_string(),
        ));
    }

    let outcome = db_ops::clear_account(pool, &target).await?;

    println!("[reset-admin] 已清除管理员账号 '{}'", target.username);
    println!(
        "[reset-admin] 已注销 {} 个登录会话，清除 {} 条登录失败记录",
        outcome.sessions, outcome.login_attempts
    );
    println!("[reset-admin] 站点已回到未初始化状态，可重新走网页初始化流程");
    println!("[reset-admin] 站点配置未受影响");

    Ok(())
}

/// 找到要操作的账号。
///
/// - 0 行 → 站点尚未初始化。
/// - 1 行 → 用它。
/// - \>1 行 → 要求显式传 `--username`。
async fn find_target_account(
    pool: &sqlx::SqlitePool,
    username: Option<&str>,
) -> Result<AccountRow, Failure> {
    let all = db_ops::list_accounts(pool).await?;

    if all.is_empty() {
        return Err(Failure::State(
            "站点尚未初始化，没有管理员账号可操作".to_string(),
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

/// 打印改密码/改名的执行计划（dry-run 用）。
fn print_update_plan(target: &AccountRow, new_username: Option<&str>, session_count: u64) {
    match new_username {
        Some(name) => println!(
            "[reset-admin] [dry-run] 将把管理员账号 '{}' 改名为 '{name}' 并重置密码",
            target.username
        ),
        None => println!(
            "[reset-admin] [dry-run] 将重置管理员账号 '{}' 的密码",
            target.username
        ),
    }
    println!("[reset-admin] [dry-run] 将注销该账号的 {session_count} 个登录会话");
}

/// 改密码/改名的交互确认。
fn confirm_update(username: &str, new_username: Option<&str>) -> Result<bool, Failure> {
    use std::io::Write;

    match new_username {
        Some(name) => print!(
            "即将把管理员 {username} 改名为 {name} 并重置密码，\
             此操作会注销该账号的所有登录会话。确认？(y/N) "
        ),
        None => print!(
            "即将重置管理员 {username} 的密码，此操作会注销该账号的所有登录会话。确认？(y/N) "
        ),
    }
    std::io::stdout()
        .flush()
        .map_err(|e| Failure::Internal(format!("刷新标准输出失败：{e}")))?;

    read_confirmation()
}

/// 清除账号的交互确认。
///
/// 措辞要说清楚**会丢什么、不会丢什么** —— 运维在这里做不可逆操作。
fn confirm_clear(username: &str) -> Result<bool, Failure> {
    use std::io::Write;

    print!(
        "即将删除管理员账号 {username}，站点将回到未初始化状态。\n\
         \x20 - 该账号的登录会话会被注销\n\
         \x20 - 该账号的登录失败记录会被清除\n\
         \x20 - 站点配置（site_config）不受影响，会保留\n\
         \n\
         确认？(y/N) "
    );
    std::io::stdout()
        .flush()
        .map_err(|e| Failure::Internal(format!("刷新标准输出失败：{e}")))?;

    read_confirmation()
}

/// 读一行确认回答。
fn read_confirmation() -> Result<bool, Failure> {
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
         运维管理员账号。没有 HTTP 接口，只有服务器 shell 能调用。\n\
         \n\
         选项：\n\
         \x20 --username <name>          要操作的账号名。省略时使用库中唯一的账号\n\
         \x20 --new-username <name>      改成的新用户名（与 --username 配合使用）\n\
         \x20 --new-password <pwd>        新的明文密码（不推荐：会进入 shell 历史）\n\
         \x20 --new-password-stdin        从标准输入读取新密码（推荐）\n\
         \x20 --clear                    清除管理员账号，站点回到未初始化状态\n\
         \x20 --yes, -y                   跳过交互确认。非交互环境必须加\n\
         \x20 --dry-run                   只做检查不改数据\n\
         \x20 --help, -h                  显示本帮助\n\
         \n\
         示例：\n\
         \x20   # 改密码\n\
         \x20   printf '新密码' | reset-admin --new-password-stdin --yes\n\
         \n\
         \x20   # 改名 + 改密码\n\
         \x20   printf '新密码' | reset-admin --username old --new-username new --new-password-stdin --yes\n\
         \n\
         \x20   # 清除账号，重新走网页初始化\n\
         \x20   reset-admin --clear --yes"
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
