//! 应用配置。
//!
//! 配置来源优先级：环境变量 > `.env` 文件 > 代码默认值。
//! 必填项缺失时启动即报错，并明确指出缺哪一项，避免带着坏状态运行。
//!
//! 环境变量清单见 `agent_outputs/backend-lead/阶段一-接口设计.md` §五。

use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("配置错误：缺少必需的环境变量 {name}（{desc}）")]
    Missing {
        name: &'static str,
        desc: &'static str,
    },
    #[error("配置错误：环境变量 {name} 的值 {value:?} 非法：{reason}")]
    Invalid {
        name: &'static str,
        value: String,
        reason: String,
    },
}

/// 数据库连接配置。
///
/// **只用 SQLite**（契约 §六 B-01）。没有方言字段 ——
/// `DATABASE_URL` 的 scheme 必须是 `sqlite://`，`db::build_pool` 会校验。
#[derive(Debug, Clone)]
pub struct DatabaseConfig {
    pub url: String,
    /// 连接池上限。SQLite 写入串行，实际会被压到 5 以内。
    pub max_connections: u32,
    pub connect_timeout_secs: u64,
}

/// 首次初始化的管理员账号（可选）。配置了就自动建号，网页初始化入口不再出现。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootstrapAdmin {
    pub username: String,
    pub password: String,
}

/// 站点配置的整体集合。
#[derive(Debug, Clone)]
pub struct Config {
    pub server_addr: SocketAddr,
    pub database: DatabaseConfig,
    pub bootstrap_admin: Option<BootstrapAdmin>,
    /// 本站对外地址。用于 CORS 白名单与写操作的来源校验。
    ///
    /// 可以是逗号分隔的多个来源（契约 §四）。第一个是主来源，
    /// 用于生成 Cookie 里的站点标识等场景。
    pub allowed_origins: Vec<String>,
    /// 前端构建产物目录，存在则挂载为静态资源。
    pub static_dir: PathBuf,
    /// 存储根目录。站点素材放在 `storage/site/`。
    pub storage_dir: PathBuf,
    /// 站点素材单文件大小上限（字节）。契约 §3.6.1。
    pub site_asset_max_size: usize,
    /// 网盘单文件大小上限（字节）。契约 §1.8，默认 100 MiB。
    ///
    /// 站点素材与网盘是两个东西 —— 素材只收 4 种图片、5 MiB，
    /// 网盘收任意类型、100 MiB。
    pub drive_upload_max_size: usize,
    /// JSON 请求体上限（字节）。
    pub max_body_bytes: usize,
    /// 普通接口超时（秒）。
    pub request_timeout_secs: u64,
    /// 健康检查超时（秒）。
    pub health_timeout_secs: u64,
    /// 会话有效期（秒）。
    pub session_ttl_secs: i64,
    /// 登录失败锁定阈值（同一用户名 15 分钟窗口内）。
    pub login_max_attempts: i32,
    /// 锁定时长（秒）。
    pub login_lockout_secs: i64,
    /// 失败统计窗口（秒）。
    pub login_window_secs: i64,
    /// 阅读量去重的盐。
    ///
    /// **不硬编码** —— 硬编码的盐等于没有盐。取不到时用会话密钥派生，
    /// 但优先读独立的环境变量，方便运维单独轮换。
    pub visitor_salt: String,
    /// 可信反向代理的 IP 列表。
    ///
    /// **只信列表里的代理发来的 `X-Forwarded-For`** ——
    /// 不采信 → 所有人共享代理 IP，去重完全失效；
    /// 无脑采信 → 访客可以自己伪造刷量。两个极端都有害，所以要列表。
    pub trusted_proxies: Vec<String>,
}

impl Config {
    /// 从环境变量与 `.env` 读取配置。
    ///
    /// `.env` 缺失不算错误，方便在容器里只用环境变量启动。
    pub fn from_env() -> Result<Self, ConfigError> {
        // `.env` 不存在时静默跳过：生产环境通常只用环境变量。
        let _ = dotenvy::dotenv();

        Ok(Self {
            server_addr: build_server_addr()?,
            database: DatabaseConfig {
                url: required("DATABASE_URL", "数据库连接串")?,
                max_connections: parse_or("DATABASE_MAX_CONNECTIONS", 10u32)?,
                connect_timeout_secs: parse_or("DATABASE_CONNECT_TIMEOUT_SECS", 10u64)?,
            },
            bootstrap_admin: BootstrapAdmin::from_parts(
                std::env::var("ADMIN_USERNAME").ok(),
                std::env::var("ADMIN_PASSWORD").ok(),
            )?,
            allowed_origins: parse_origins(&required("APP_ORIGIN", "站点对外地址")?)?,
            static_dir: PathBuf::from(env_or("STATIC_DIR", "./frontend/dist")),
            storage_dir: PathBuf::from(env_or("STORAGE_DIR", "./storage")),
            // 契约 §五：站点素材单文件上限默认 5 MiB
            site_asset_max_size: parse_or("SITE_ASSET_MAX_SIZE", 5 * 1024 * 1024usize)?,
            // 契约 §1.8：网盘单文件上限默认 100 MiB（B-27）
            drive_upload_max_size: parse_or("DRIVE_UPLOAD_MAX_SIZE", 100 * 1024 * 1024usize)?,
            // 契约 §四：JSON 请求体上限 1 MiB
            max_body_bytes: parse_or("MAX_BODY_BYTES", 1024 * 1024usize)?,
            request_timeout_secs: parse_or("REQUEST_TIMEOUT_SECS", 15u64)?,
            health_timeout_secs: parse_or("HEALTH_TIMEOUT_SECS", 2u64)?,
            session_ttl_secs: parse_or("SESSION_TTL_SECONDS", 604800i64)?,
            login_max_attempts: parse_or("LOGIN_MAX_ATTEMPTS", 5i32)?,
            login_lockout_secs: parse_or("LOGIN_LOCKOUT_SECS", 900i64)?,
            login_window_secs: parse_or("LOGIN_WINDOW_SECS", 900i64)?,
            visitor_salt: visitor_salt()?,
            trusted_proxies: parse_trusted_proxies(&env_or("TRUSTED_PROXIES", "")),
        })
    }

    /// 静态资源目录是否存在。存在才挂载，缺失只告警不致命。
    pub fn static_dir_exists(&self) -> bool {
        self.static_dir.is_dir()
    }

    /// 会话有效期对应的 `Max-Age`（秒）。
    pub fn session_max_age(&self) -> i64 {
        self.session_ttl_secs
    }

    /// 网盘上传路由的请求体上限。
    ///
    /// 比单文件上限多留 1 MiB 给 multipart 的头部开销 ——
    /// 真正的大小限制由 `DRIVE_UPLOAD_MAX_SIZE` 在流式落盘时判断。
    ///
    /// 这个值给路由的 `DefaultBodyLimit` 用；中间件里的
    /// `DRIVE_UPLOAD_MAX_BODY_BYTES` 是同一个数的编译期版本 ——
    /// 中间件拿不到 `Config`，只能用一个常量。
    /// 两处不一致会导致"路由放行但中间件拒绝"或反过来。
    pub fn drive_upload_body_limit(&self) -> usize {
        self.drive_upload_max_size.saturating_add(1024 * 1024)
    }
}

impl BootstrapAdmin {
    /// 从用户名和密码构造。两者都为空才算未配置。
    ///
    /// 只传一个说明部署配置写错了，报错比默默跳过更好。
    ///
    /// 做成纯函数（而不是直接读环境变量）是为了能单测：
    /// 直接读 `std::env` 的测试会互相干扰 —— 进程级环境变量是共享的。
    pub fn from_parts(
        username: Option<String>,
        password: Option<String>,
    ) -> Result<Option<Self>, ConfigError> {
        let username = username.filter(|v| !v.trim().is_empty());
        let password = password.filter(|v| !v.is_empty());

        match (username, password) {
            (None, None) => Ok(None),
            (Some(u), Some(p)) => Ok(Some(Self {
                username: u,
                password: p,
            })),
            (Some(_), None) => Err(ConfigError::Missing {
                name: "ADMIN_PASSWORD",
                desc: "环境变量初始化需要同时设置 ADMIN_USERNAME 与 ADMIN_PASSWORD",
            }),
            (None, Some(_)) => Err(ConfigError::Missing {
                name: "ADMIN_USERNAME",
                desc: "环境变量初始化需要同时设置 ADMIN_USERNAME 与 ADMIN_PASSWORD",
            }),
        }
    }
}

/// 拼装监听地址。`APP_HOST` + `APP_PORT` 分别配置。
fn build_server_addr() -> Result<SocketAddr, ConfigError> {
    let host = env_or("APP_HOST", "0.0.0.0");
    let port = parse_or("APP_PORT", 3000u16)?;

    Ok(SocketAddr::new(parse_host(&host)?, port))
}

/// 解析监听地址里的 IP。
fn parse_host(host: &str) -> Result<IpAddr, ConfigError> {
    host.parse::<IpAddr>().map_err(|e| ConfigError::Invalid {
        name: "APP_HOST",
        value: host.to_string(),
        reason: format!("{e}"),
    })
}

fn required(name: &'static str, desc: &'static str) -> Result<String, ConfigError> {
    match std::env::var(name) {
        Ok(v) if !v.trim().is_empty() => Ok(v),
        _ => Err(ConfigError::Missing { name, desc }),
    }
}

fn env_or(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_string())
}

/// 把逗号分隔的来源串拆成白名单。
///
/// 去空白、去尾部斜杠、丢掉空项；全空说明配置写错了。
fn parse_origins(raw: &str) -> Result<Vec<String>, ConfigError> {
    let list: Vec<String> = raw
        .split(',')
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
        .collect();

    if list.is_empty() {
        return Err(ConfigError::Invalid {
            name: "APP_ORIGIN",
            value: raw.to_string(),
            reason: "至少要配置一个来源".to_string(),
        });
    }

    Ok(list)
}

fn parse_or<T>(name: &'static str, default: T) -> Result<T, ConfigError>
where
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    match std::env::var(name) {
        Ok(v) => parse_value(name, &v),
        Err(_) => Ok(default),
    }
}

/// 解析一个字符串值。抽出来便于单测（不碰环境变量）。
fn parse_value<T>(name: &'static str, value: &str) -> Result<T, ConfigError>
where
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    value.parse::<T>().map_err(|e| ConfigError::Invalid {
        name,
        value: value.to_string(),
        reason: e.to_string(),
    })
}

/// 取阅读量去重的盐。
///
/// 优先读独立的 `VISITOR_SALT`；没有就退回 `SESSION_SECRET` —— 同源也行，
/// 至少不是硬编码。
fn visitor_salt() -> Result<String, ConfigError> {
    if let Ok(salt) = std::env::var("VISITOR_SALT") {
        if !salt.trim().is_empty() {
            return Ok(salt);
        }
    }

    if let Ok(secret) = std::env::var("SESSION_SECRET") {
        if !secret.trim().is_empty() {
            return Ok(secret);
        }
    }

    // 两条路都没有 → 站点没配密钥。
    //
    // **不硬编码常量**（硬编码的盐等于没有盐），但也不因此拒绝启动 ——
    // 阶段一的部署里没有这个环境变量，直接报错会让存量站点起不来。
    // 折中：每次启动生成一个随机盐并告警。
    //
    // 副作用要清楚：**重启会让所有历史去重记录失效**（哈希全变），
    // 等于去重窗口重置。持久部署应该显式配 `VISITOR_SALT`。
    tracing::warn!(
        "未配置 VISITOR_SALT 或 SESSION_SECRET，本次启动使用随机盐；重启会导致阅读量去重窗口重置"
    );
    Ok(uuid::Uuid::new_v4().to_string())
}

/// 解析可信代理列表。空串 → 空列表（不采信任何代理头）。
fn parse_trusted_proxies(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_value_reports_invalid_value() {
        let err = parse_value::<u32>("APP_PORT", "not-a-number").unwrap_err();

        match err {
            ConfigError::Invalid { name, value, .. } => {
                assert_eq!(name, "APP_PORT");
                assert_eq!(value, "not-a-number");
            }
            other => panic!("期望 Invalid 错误，实际：{other:?}"),
        }
    }

    #[test]
    fn parse_value_accepts_valid_value() {
        assert_eq!(parse_value::<u16>("APP_PORT", "8080").unwrap(), 8080);
    }

    #[test]
    fn drive_upload_body_limit_leaves_headroom_over_file_limit() {
        // 路由的 body limit 必须比单文件上限大 ——
        // multipart 的头部开销要占地方，否则刚好 100 MiB 的文件会被卡掉。
        let mut config = minimal_config();
        config.drive_upload_max_size = 100 * 1024 * 1024;

        assert_eq!(
            config.drive_upload_body_limit(),
            config.drive_upload_max_size + 1024 * 1024
        );
    }

    #[test]
    fn drive_upload_body_limit_matches_middleware_constant() {
        // 中间件用的是编译期常量，配置用的是运行时值。
        // 默认配置下两者必须相等 ——
        // 不一致会出现"路由放行但中间件拒绝"或反过来。
        let config = minimal_config();

        assert_eq!(
            config.drive_upload_body_limit(),
            crate::middleware::body_limit::DRIVE_UPLOAD_MAX_BODY_BYTES,
            "配置算出的 body limit 与中间件的常量不一致"
        );
    }

    /// 构造一份与运行期无关的最小配置。
    ///
    /// **不读环境变量** —— 单元测试不能依赖外部环境：
    /// 别的测试改一下环境变量，这个测试就挂了。
    fn minimal_config() -> Config {
        Config {
            server_addr: "127.0.0.1:8080".parse().expect("地址应当能解析"),
            database: DatabaseConfig {
                url: "sqlite::memory:".to_string(),
                max_connections: 5,
                connect_timeout_secs: 10,
            },
            bootstrap_admin: None,
            allowed_origins: vec!["http://localhost:5173".to_string()],
            static_dir: PathBuf::from("./frontend/dist"),
            storage_dir: PathBuf::from("./storage"),
            site_asset_max_size: 5 * 1024 * 1024,
            drive_upload_max_size: 100 * 1024 * 1024,
            max_body_bytes: 1024 * 1024,
            request_timeout_secs: 15,
            health_timeout_secs: 2,
            session_ttl_secs: 604800,
            login_max_attempts: 5,
            login_lockout_secs: 900,
            login_window_secs: 900,
            visitor_salt: "test-salt".to_string(),
            trusted_proxies: Vec::new(),
        }
    }

    #[test]
    fn parse_or_falls_back_to_default_when_absent() {
        let name = "JID_TEST_ABSENT_NUM";
        std::env::remove_var(name);
        assert_eq!(parse_or(name, 42u32).unwrap(), 42);
    }

    #[test]
    fn missing_required_env_reports_name_and_desc() {
        let err = required("JID_TEST_ABSENT_STR", "测试项").unwrap_err();
        match err {
            ConfigError::Missing { name, desc } => {
                assert_eq!(name, "JID_TEST_ABSENT_STR");
                assert_eq!(desc, "测试项");
            }
            other => panic!("期望 Missing 错误，实际：{other:?}"),
        }
    }

    #[test]
    fn bootstrap_admin_requires_both_fields() {
        let err = BootstrapAdmin::from_parts(Some("root".to_string()), None).unwrap_err();

        match err {
            ConfigError::Missing { name, .. } => assert_eq!(name, "ADMIN_PASSWORD"),
            other => panic!("期望 Missing 错误，实际：{other:?}"),
        }
    }

    #[test]
    fn bootstrap_admin_requires_username_too() {
        let err = BootstrapAdmin::from_parts(None, Some("abcd1234efgh".to_string())).unwrap_err();

        match err {
            ConfigError::Missing { name, .. } => assert_eq!(name, "ADMIN_USERNAME"),
            other => panic!("期望 Missing 错误，实际：{other:?}"),
        }
    }

    #[test]
    fn bootstrap_admin_is_none_when_not_configured() {
        assert!(BootstrapAdmin::from_parts(None, None).unwrap().is_none());
    }

    #[test]
    fn bootstrap_admin_ignores_blank_username() {
        // 只有空白用户名等于没配
        assert!(BootstrapAdmin::from_parts(Some("   ".to_string()), None)
            .unwrap()
            .is_none());
    }

    #[test]
    fn bootstrap_admin_is_kept_when_both_set() {
        let admin =
            BootstrapAdmin::from_parts(Some("root".to_string()), Some("abcd1234efgh".to_string()))
                .unwrap()
                .expect("两个都设置时应有值");

        assert_eq!(admin.username, "root");
        assert_eq!(admin.password, "abcd1234efgh");
    }

    #[test]
    fn parse_host_accepts_ipv4() {
        let addr: SocketAddr = SocketAddr::new(parse_host("127.0.0.1").unwrap(), 9999);
        assert!(addr.ip().is_loopback());
        assert_eq!(addr.port(), 9999);
    }

    #[test]
    fn parse_host_accepts_ipv6() {
        let addr: SocketAddr = SocketAddr::new(parse_host("::1").unwrap(), 9999);
        assert!(addr.ip().is_loopback());
    }

    #[test]
    fn invalid_host_is_rejected() {
        let err = parse_host("not-an-ip").unwrap_err();
        assert!(matches!(
            err,
            ConfigError::Invalid {
                name: "APP_HOST",
                ..
            }
        ));
    }

    #[test]
    fn parse_origins_splits_on_comma() {
        let list = parse_origins("http://localhost:5173,https://jid.example.com").unwrap();
        assert_eq!(
            list,
            vec![
                "http://localhost:5173".to_string(),
                "https://jid.example.com".to_string()
            ]
        );
    }

    #[test]
    fn parse_origins_trims_whitespace_and_trailing_slash() {
        let list = parse_origins(" http://localhost:5173/ , https://jid.example.com/ ").unwrap();
        assert_eq!(
            list,
            vec![
                "http://localhost:5173".to_string(),
                "https://jid.example.com".to_string()
            ]
        );
    }

    #[test]
    fn parse_origins_rejects_empty_list() {
        let err = parse_origins(" , ").unwrap_err();
        assert!(matches!(
            err,
            ConfigError::Invalid {
                name: "APP_ORIGIN",
                ..
            }
        ));
    }

    #[test]
    fn trusted_proxies_default_to_empty_list() {
        // 空列表 = 不采信任何代理头 —— 站点直连时这是正确行为
        assert!(parse_trusted_proxies("").is_empty());
        assert!(parse_trusted_proxies("   ").is_empty());
    }

    #[test]
    fn trusted_proxies_splits_and_trims() {
        let list = parse_trusted_proxies(" 10.0.0.1 , 192.168.1.1 ");
        assert_eq!(
            list,
            vec!["10.0.0.1".to_string(), "192.168.1.1".to_string()]
        );
    }
}
