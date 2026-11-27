//! 运维命令的参数解析与校验。
//!
//! **纯逻辑，不碰数据库、不读环境变量**，所以能直接单测。
//!
//! 参数语义（契约 §五 之二 + 后续扩展）：
//!
//! | 参数 | 含义 |
//! | --- | --- |
//! | `--username` | **要操作的账号**（定位用）。不是新名字 |
//! | `--new-username` | 新的用户名（改名用） |
//! | `--new-password` / `--new-password-stdin` | 新密码 |
//! | `--clear` | 清除管理员账号，站点回到未初始化 |

use crate::services::validation;

/// 退出码。契约 §五 之二「退出码」表。
///
/// 语义沿用契约原表，扩展能力没有另起一套 —— 新增失败场景映射到
/// 语义最接近的既有码：
///
/// - `--new-username` 校验失败 → `PASSWORD`? 不行，语义不对。
///   用户名校验失败与密码强度失败都是「输入不合法」，但退出码表里
///   只区分了密码。这里把用户名校验失败也归到 `PASSWORD`（=4），
///   会误导运维以为是密码问题。
///   因此扩展表：用户名校验失败复用 `USAGE`（=2）—— 参数不合法，
///   与「未知参数」「互斥」同类。
pub mod exit_code {
    /// 成功（含 `--dry-run` 的检查通过）。
    pub const SUCCESS: u8 = 0;
    /// 内部错误（数据库连接失败等）。
    pub const INTERNAL: u8 = 1;
    /// 参数错误（缺参数、参数互斥、非交互环境缺 `--yes`、用户名不合法）。
    pub const USAGE: u8 = 2;
    /// 状态错误（账号不存在、尚无账号、账号不唯一）。
    pub const STATE: u8 = 3;
    /// 密码强度校验失败。
    pub const PASSWORD: u8 = 4;
}

/// 命令失败。分成几类是为了映射到不同的退出码。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// 参数错误 → 退出码 2。
    Usage(String),
    /// 状态错误 → 退出码 3。
    State(String),
    /// 密码强度校验失败 → 退出码 4。
    Password(String),
    /// 内部错误 → 退出码 1。
    Internal(String),
}

impl Failure {
    /// 对应的退出码。
    pub fn exit_code(&self) -> u8 {
        match self {
            Failure::Usage(_) => exit_code::USAGE,
            Failure::State(_) => exit_code::STATE,
            Failure::Password(_) => exit_code::PASSWORD,
            Failure::Internal(_) => exit_code::INTERNAL,
        }
    }

    /// 展示用的文案。
    pub fn message(&self) -> &str {
        match self {
            Failure::Usage(m) | Failure::State(m) | Failure::Password(m) | Failure::Internal(m) => {
                m
            }
        }
    }
}

/// 命令要执行的动作。
///
/// 三种模式互斥：`--clear` 不与改密码/改名同时出现。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// 重置密码（可能同时改名）。
    UpdatePassword {
        /// 新用户名。`None` 表示保持原用户名不变。
        new_username: Option<String>,
    },
    /// 清除管理员账号，站点回到未初始化状态。
    Clear,
}

/// 解析后的参数。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Args {
    /// 要操作的账号名。`None` 表示使用库中唯一的账号。
    pub username: Option<String>,
    /// 新用户名。`None` 表示不改名。
    pub new_username: Option<String>,
    /// 新密码（明文，来自 `--new-password`）。
    pub new_password: Option<String>,
    /// 从标准输入读新密码。
    pub new_password_stdin: bool,
    /// 清除管理员账号。
    pub clear: bool,
    /// 跳过交互确认。
    pub yes: bool,
    /// 只做检查不改数据。
    pub dry_run: bool,
    /// 打印用法后退出。
    pub help: bool,
}

impl Args {
    /// 这次要执行什么动作。
    ///
    /// `--clear` 优先 —— 但参数校验阶段已经保证 `--clear` 不与改密码互斥，
    /// 所以这里不会有歧义。
    pub fn action(&self) -> Action {
        if self.clear {
            Action::Clear
        } else {
            Action::UpdatePassword {
                new_username: self.new_username.clone(),
            }
        }
    }
}

/// 解析命令行参数并做互斥/必填校验。
///
/// 纯函数：只吃字符串迭代器，不碰全局状态。
pub fn parse_args<I: Iterator<Item = String>>(args: I) -> Result<Args, Failure> {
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
            "--new-username" => {
                let value = iter
                    .next()
                    .ok_or_else(|| Failure::Usage("--new-username 需要一个值".to_string()))?;
                parsed.new_username = Some(value);
            }
            "--new-password" => {
                let value = iter
                    .next()
                    .ok_or_else(|| Failure::Usage("--new-password 需要一个值".to_string()))?;
                parsed.new_password = Some(value);
            }
            "--new-password-stdin" => parsed.new_password_stdin = true,
            "--clear" | "--reset-setup" => parsed.clear = true,
            "--yes" | "-y" => parsed.yes = true,
            "--dry-run" => parsed.dry_run = true,
            "--help" | "-h" => parsed.help = true,
            other => {
                return Err(Failure::Usage(format!("未知参数：{other}")));
            }
        }
    }

    // --help 单独放行：它不该受「必须提供密码」这类校验约束
    if parsed.help {
        return Ok(parsed);
    }

    validate(&parsed)?;
    Ok(parsed)
}

/// 参数的互斥与必填校验。
///
/// 单独抽出来是因为「哪些参数组合非法」是纯规则，值得单独测。
fn validate(args: &Args) -> Result<(), Failure> {
    // `--clear` 是独立模式：它不做任何密码/用户名改动。
    if args.clear {
        if args.new_password.is_some() || args.new_password_stdin {
            return Err(Failure::Usage(
                "--clear 不能与 --new-password / --new-password-stdin 同时使用".to_string(),
            ));
        }

        if args.new_username.is_some() {
            return Err(Failure::Usage(
                "--clear 不能与 --new-username 同时使用".to_string(),
            ));
        }

        return Ok(());
    }

    match (&args.new_password, args.new_password_stdin) {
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

    Ok(())
}

/// 校验新用户名。
///
/// **复用网页初始化的同一份规则**（契约 §3.3.1）——
/// 运维改的名字和网页建号时的名字必须是同一套标准，
/// 否则会出现「网页建不出、CLI 能建出」的账号。
///
/// 规则本身不在这里另写：直接调 [`validation::validate_username`]。
pub fn validate_new_username(username: &str) -> Result<(), Failure> {
    validation::validate_username(username).map_err(|e| Failure::Usage(e.to_string()))
}
