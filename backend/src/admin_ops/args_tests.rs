//! `admin_ops::args` 的单元测试。
//!
//! 拆成独立文件，让 args.rs 保持在 400 行以内。

use super::args::{exit_code, parse_args, validate_new_username, Action, Args, Failure};

fn parse(args: &[&str]) -> Result<Args, Failure> {
    parse_args(args.iter().map(|s| s.to_string()))
}

#[test]
fn parses_new_username() {
    // 改名必须同时给密码：改名要清空会话，等效于重置凭据，
    // 不该出现「只改名不换密码」这种中间状态
    let args = parse(&[
        "--username",
        "old",
        "--new-username",
        "new",
        "--new-password",
        "JidSite2026",
    ])
    .unwrap();
    assert_eq!(args.username.as_deref(), Some("old"));
    assert_eq!(args.new_username.as_deref(), Some("new"));
}

#[test]
fn rejects_new_username_without_password() {
    // 只改名不给密码 → 参数错误
    let err = parse(&["--username", "old", "--new-username", "new"]).unwrap_err();
    assert_eq!(err.exit_code(), exit_code::USAGE);
    assert!(err.message().contains("--new-password"));
}

#[test]
fn parses_clear_flag() {
    let args = parse(&["--clear"]).unwrap();
    assert!(args.clear);
    assert_eq!(args.action(), Action::Clear);
}

#[test]
fn reset_setup_is_an_alias_of_clear() {
    let args = parse(&["--reset-setup"]).unwrap();
    assert!(args.clear);
}

#[test]
fn username_alone_with_password_only_updates_password() {
    let args = parse(&["--username", "jason", "--new-password", "JidSite2026"]).unwrap();
    assert_eq!(args.new_username, None);
    assert_eq!(args.action(), Action::UpdatePassword { new_username: None });
}

#[test]
fn username_and_new_username_together_request_rename() {
    let args = parse(&[
        "--username",
        "jason",
        "--new-username",
        "jason2",
        "--new-password",
        "JidSite2026",
    ])
    .unwrap();

    assert_eq!(
        args.action(),
        Action::UpdatePassword {
            new_username: Some("jason2".to_string())
        }
    );
}

#[test]
fn new_username_without_username_targets_the_only_account() {
    let args = parse(&["--new-username", "jason2", "--new-password", "JidSite2026"]).unwrap();
    assert_eq!(args.username, None);
    assert_eq!(
        args.action(),
        Action::UpdatePassword {
            new_username: Some("jason2".to_string())
        }
    );
}

#[test]
fn clear_is_mutually_exclusive_with_new_password() {
    let err = parse(&["--clear", "--new-password", "JidSite2026"]).unwrap_err();
    assert_eq!(err.exit_code(), exit_code::USAGE);
    assert!(err.message().contains("--clear"));
}

#[test]
fn clear_is_mutually_exclusive_with_new_password_stdin() {
    let err = parse(&["--clear", "--new-password-stdin"]).unwrap_err();
    assert_eq!(err.exit_code(), exit_code::USAGE);
}

#[test]
fn clear_is_mutually_exclusive_with_new_username() {
    let err = parse(&["--clear", "--new-username", "jason2"]).unwrap_err();
    assert_eq!(err.exit_code(), exit_code::USAGE);
    assert!(err.message().contains("--new-username"));
}

#[test]
fn clear_does_not_require_a_password() {
    // --clear 不改密码，所以不该要求密码参数
    assert!(parse(&["--clear"]).is_ok());
}

#[test]
fn rejects_missing_password() {
    let err = parse(&["--username", "jason"]).unwrap_err();
    assert_eq!(err.exit_code(), exit_code::USAGE);
    assert!(err.message().contains("--new-password"));
}

#[test]
fn rejects_both_password_sources() {
    let err = parse(&["--new-password", "JidSite2026", "--new-password-stdin"]).unwrap_err();
    assert_eq!(err.exit_code(), exit_code::USAGE);
}

#[test]
fn rejects_unknown_argument() {
    let err = parse(&["--nope"]).unwrap_err();
    assert_eq!(err.exit_code(), exit_code::USAGE);
    assert!(err.message().contains("未知参数"));
}

#[test]
fn rejects_argument_without_value() {
    for flag in ["--username", "--new-username", "--new-password"] {
        let err = parse(&[flag]).unwrap_err();
        assert_eq!(
            err.exit_code(),
            exit_code::USAGE,
            "{flag} 缺值应当报参数错误"
        );
        assert!(err.message().contains("需要一个值"));
    }
}

#[test]
fn parses_yes_and_dry_run() {
    let args = parse(&["--clear", "--yes", "--dry-run"]).unwrap();
    assert!(args.yes);
    assert!(args.dry_run);
}

#[test]
fn parses_short_yes_flag() {
    let args = parse(&["--clear", "-y"]).unwrap();
    assert!(args.yes);
}

// ---- 新用户名校验：与网页初始化同一套规则 ----

#[test]
fn accepts_valid_new_username() {
    assert!(validate_new_username("jason2").is_ok());
    assert!(validate_new_username("jason_dev").is_ok());
    assert!(validate_new_username("jason-dev").is_ok());
}

#[test]
fn rejects_too_short_new_username() {
    let err = validate_new_username("ab").unwrap_err();
    assert_eq!(err.exit_code(), exit_code::USAGE);
}

#[test]
fn rejects_too_long_new_username() {
    let long = "a".repeat(33);
    assert!(validate_new_username(&long).is_err());
}

#[test]
fn rejects_new_username_with_space() {
    // 用户名不允许空格 —— 与网页初始化一致
    let err = validate_new_username("Jason Shen").unwrap_err();
    assert_eq!(err.exit_code(), exit_code::USAGE);
    assert!(err.message().contains("用户名"));
}

#[test]
fn rejects_all_numeric_new_username() {
    assert!(validate_new_username("12345").is_err());
}

#[test]
fn rejects_new_username_with_special_chars() {
    assert!(validate_new_username("jason@home").is_err());
    assert!(validate_new_username("jason.home").is_err());
}

#[test]
fn failure_maps_to_distinct_exit_codes() {
    assert_eq!(Failure::Usage("x".into()).exit_code(), exit_code::USAGE);
    assert_eq!(Failure::State("x".into()).exit_code(), exit_code::STATE);
    assert_eq!(
        Failure::Password("x".into()).exit_code(),
        exit_code::PASSWORD
    );
    assert_eq!(
        Failure::Internal("x".into()).exit_code(),
        exit_code::INTERNAL
    );
}
