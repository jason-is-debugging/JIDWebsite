//! 网盘名称清洗与路径安全 —— 单元测试。
//!
//! 逻辑在 `mod.rs`，测试单独放一个文件 ——
//! 两者加起来超过 400 行，混在一起会超限。

use std::path::Path;

use super::*;

#[test]
fn accepts_plain_name() {
    let c = clean_name("images", "目录名").unwrap();
    assert_eq!(c.value, "images");
    assert_eq!(c.extension, "");
}

#[test]
fn accepts_name_with_extension() {
    let c = clean_name("cover.png", "文件名").unwrap();
    assert_eq!(c.value, "cover.png");
    assert_eq!(c.extension, "png");
}

#[test]
fn accepts_chinese_name() {
    let c = clean_name("报告.pdf", "文件名").unwrap();
    assert_eq!(c.value, "报告.pdf");
    assert_eq!(c.extension, "pdf");
}

#[test]
fn accepts_name_with_spaces() {
    let c = clean_name("my file.txt", "文件名").unwrap();
    assert_eq!(c.value, "my file.txt");
}

#[test]
fn trims_leading_whitespace() {
    // 首部空白可以 trim —— 不会造成磁盘与库里的名字对不上
    let c = clean_name("  a.txt", "文件名").unwrap();
    assert_eq!(c.value, "a.txt");
}

#[test]
fn rejects_trailing_whitespace() {
    // 尾部空白必须拒绝 —— Windows 会自己删掉它，
    // 于是磁盘上是 `abc`、库里是 `abc `，名字对不上
    assert!(clean_name("a.txt  ", "文件名").is_err());
}

#[test]
fn rejects_empty_and_blank_name() {
    assert!(clean_name("", "文件名").is_err());
    assert!(clean_name("   ", "文件名").is_err());
    assert!(clean_name("\t\n", "文件名").is_err());
}

#[test]
fn rejects_path_separators() {
    assert!(clean_name("a/b.txt", "文件名").is_err());
    assert!(clean_name("a\\b.txt", "文件名").is_err());
    assert!(clean_name("/etc/passwd", "文件名").is_err());
    assert!(clean_name("..\\evil", "文件名").is_err());
}

#[test]
fn rejects_parent_traversal() {
    assert!(clean_name("..", "文件名").is_err());
    assert!(clean_name("a/../../b.sh", "文件名").is_err());
    assert!(clean_name("../secret", "文件名").is_err());
}

#[test]
fn rejects_dot_only_name() {
    assert!(clean_name(".", "文件名").is_err());
}

#[test]
fn accepts_four_dots_with_extension() {
    // `....txt` 不是 `..`，契约 §1.4.1 明确说接受
    let c = clean_name("....txt", "文件名").unwrap();
    assert_eq!(c.value, "....txt");
}

#[test]
fn accepts_hidden_file() {
    // 以点开头合法 —— 不是结尾
    let c = clean_name(".hidden", "文件名").unwrap();
    assert_eq!(c.value, ".hidden");
    assert_eq!(c.extension, "", ".hidden 没有扩展名");
}

#[test]
fn rejects_windows_forbidden_chars() {
    for c in ['<', '>', ':', '"', '|', '?', '*'] {
        let name = format!("a{c}b.txt");
        assert!(
            clean_name(&name, "文件名").is_err(),
            "应当拒绝含 {c} 的名字"
        );
    }
}

#[test]
fn rejects_control_chars() {
    assert!(clean_name("a\u{0}b.txt", "文件名").is_err());
    assert!(clean_name("a\nb.txt", "文件名").is_err());
    assert!(clean_name("a\u{7F}b.txt", "文件名").is_err());
}

#[test]
fn rejects_trailing_space_or_dot() {
    assert!(clean_name("abc ", "文件名").is_err());
    assert!(clean_name("abc.", "文件名").is_err());
    assert!(clean_name("dir. ", "文件名").is_err());
}

#[test]
fn enforces_length_boundaries() {
    // 255 字符接受
    let max = "a".repeat(NAME_MAX_LEN);
    assert!(clean_name(&max, "文件名").is_ok());

    // 256 字符拒绝
    let over = "a".repeat(NAME_MAX_LEN + 1);
    assert!(clean_name(&over, "文件名").is_err());
}

#[test]
fn length_is_counted_in_characters_not_bytes() {
    // 255 个中文字符 = 765 字节，但按字符数是 255 —— 应当接受
    let name = "中".repeat(NAME_MAX_LEN);
    assert!(clean_name(&name, "文件名").is_ok());
}

#[test]
fn enforces_extension_length_limit() {
    // 16 字符扩展名接受
    let ok = format!("a.{}", "b".repeat(EXTENSION_MAX_LEN));
    assert!(clean_name(&ok, "文件名").is_ok());

    // 17 字符拒绝
    let over = format!("a.{}", "b".repeat(EXTENSION_MAX_LEN + 1));
    assert!(clean_name(&over, "文件名").is_err());
}

#[test]
fn rejects_non_alphanumeric_extension() {
    assert!(clean_name("a.b-c", "文件名").is_err());
    assert!(clean_name("a.b c", "文件名").is_err());
}

#[test]
fn extension_is_lowercased() {
    let c = clean_name("COVER.PNG", "文件名").unwrap();
    assert_eq!(c.extension, "png");
    // 名字本身保持原样 —— 保留用户输入的大小写
    assert_eq!(c.value, "COVER.PNG");
}

#[test]
fn trailing_dot_has_no_extension() {
    // `a.` 以点结尾 —— 已经被"不能以点结尾"规则拒掉
    assert!(clean_name("a.", "文件名").is_err());
}

#[test]
fn rejects_every_listed_extension() {
    for ext in REJECTED_EXTENSIONS {
        let name = format!("payload.{ext}");
        assert!(is_rejected_extension(ext), "扩展名 {ext} 应当在拒绝清单里");
        assert!(
            ensure_extension_allowed(ext).is_err(),
            "扩展名 {ext} 应当被拒绝"
        );
        assert!(!name.is_empty());
    }
}

#[test]
fn allows_common_safe_extensions() {
    for ext in [
        "png", "jpg", "jpeg", "gif", "pdf", "txt", "md", "zip", "mp4", "json",
    ] {
        assert!(!is_rejected_extension(ext), "扩展名 {ext} 不该被拒绝");
        assert!(ensure_extension_allowed(ext).is_ok());
    }
}

#[test]
fn empty_extension_is_not_rejected() {
    assert!(!is_rejected_extension(""));
    assert!(ensure_extension_allowed("").is_ok());
}

#[test]
fn rejected_extension_check_is_case_insensitive() {
    // 上传时扩展名已小写化，但防御性检查也该是大小写不敏感的
    assert!(is_rejected_extension("EXE"));
    assert!(is_rejected_extension("Sh"));
}

#[test]
fn joins_paths_without_leading_slash() {
    assert_eq!(join_path("", "media"), "media");
    assert_eq!(join_path("media", "images"), "media/images");
    assert_eq!(join_path("media/images", "a.png"), "media/images/a.png");
}

#[test]
fn resolves_path_inside_root() {
    let root = Path::new("/tmp/jid-storage/drive");
    let path = resolve_within_root(root, "media/images/a.png").unwrap();
    assert!(path.starts_with(root));
    assert!(is_within_root(root, &path));
}

#[test]
fn resolves_empty_relative_path_to_root_itself() {
    let root = Path::new("/tmp/jid-storage/drive");
    let path = resolve_within_root(root, "").unwrap();
    assert_eq!(path, root);
}

#[test]
fn rejects_paths_escaping_root() {
    let root = Path::new("/tmp/jid-storage/drive");
    assert!(resolve_within_root(root, "../etc/passwd").is_err());
    assert!(resolve_within_root(root, "a/../../etc").is_err());
    assert!(resolve_within_root(root, "./a").is_err());
    assert!(resolve_within_root(root, "a//b").is_err());
}

#[test]
fn rejects_segment_with_backslash_separator() {
    let root = Path::new("/tmp/jid-storage/drive");
    // 反斜杠在 Windows 上是分隔符 —— 不能混进路径段
    assert!(resolve_within_root(root, "a\\b").is_err());
    assert!(resolve_within_root(root, "a\\..\\b").is_err());
}

#[test]
fn accepts_multi_segment_relative_path() {
    // 正斜杠是路径分隔符，`a/b` 是合法的两段相对路径
    // （与 `media/images/a.png` 同形）
    let root = Path::new("/tmp/jid-storage/drive");
    let path = resolve_within_root(root, "a/b").unwrap();
    assert_eq!(path, Path::new("/tmp/jid-storage/drive/a/b"));
}
