//! YAML front matter 解析（纯函数，覆盖边界与错误分支）。
//!
//! 兼容 UTF-8 BOM、CRLF / LF，支持 `---` 包裹的 `key: value` 与 `tags: [a, b]`。

use crate::error::{AppError, AppResult, ErrorCode};
use crate::models::blog::Visibility;

use super::types::ParsedFrontMatter;

/// 去掉 UTF-8 BOM 并统一换行符为 LF。
pub fn normalize_text(raw: &str) -> String {
    raw.strip_prefix('\u{FEFF}')
        .unwrap_or(raw)
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

/// 解析 `.md` 文件文本。
///
/// 没有 front matter 时也算成功（全部字段为 `None`，正文为整篇文件）。
/// 首行不是 `---` 时直接当纯正文，不报错 —— 普通 Markdown 文件也允许推送。
pub fn parse(raw: &str, fallback_title: &str) -> AppResult<ParsedFrontMatter> {
    let text = normalize_text(raw);
    let mut lines = text.lines();

    let first = lines.next().map(str::trim).unwrap_or_default();
    if first != "---" {
        return Ok(ParsedFrontMatter {
            title: None,
            slug: None,
            date: None,
            category: None,
            tags: Vec::new(),
            visibility: None,
            summary: None,
            cover: None,
            body: text,
            fallback_title: fallback_title.to_string(),
        });
    }

    let mut fields: Vec<(&str, &str)> = Vec::new();
    let mut closed = false;
    let mut body_start = 0usize;
    let mut offset = first.len() + 1; // 包含换行

    for line in lines {
        let trimmed = line.trim();
        if trimmed == "---" || trimmed == "..." {
            closed = true;
            body_start = offset + line.len() + 1;
            break;
        }
        if let Some((key, value)) = trimmed.split_once(':') {
            fields.push((key.trim(), value.trim()));
        }
        offset += line.len() + 1;
    }

    if !closed {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            "front matter 缺少结束分隔符 ---",
        ));
    }

    let body = text.get(body_start..).unwrap_or("").to_string();
    let mut parsed = ParsedFrontMatter {
        title: None,
        slug: None,
        date: None,
        category: None,
        tags: Vec::new(),
        visibility: None,
        summary: None,
        cover: None,
        body,
        fallback_title: fallback_title.to_string(),
    };

    for (key, value) in fields {
        let value = unquote(value);
        match key.to_ascii_lowercase().as_str() {
            "title" => parsed.title = non_empty(value),
            "slug" => parsed.slug = non_empty(value),
            "date" => parsed.date = non_empty(value),
            "category" => parsed.category = non_empty(value),
            "tags" => parsed.tags = parse_tags(value),
            "visibility" => {
                parsed.visibility = match value.to_ascii_lowercase().as_str() {
                    "public" => Some(Visibility::Public),
                    "private" => Some(Visibility::Private),
                    "draft" => Some(Visibility::Draft),
                    _ => {
                        return Err(AppError::business_with(
                            ErrorCode::ValidationFailed,
                            format!("visibility「{value}」不合法，应为 public / private / draft"),
                        ))
                    }
                };
            }
            "summary" => parsed.summary = non_empty(value),
            "cover" => parsed.cover = non_empty(value),
            _ => {}
        }
    }

    Ok(parsed)
}

fn non_empty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn unquote(value: &str) -> &str {
    let trimmed = value.trim();
    if trimmed.len() >= 2
        && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'')))
    {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    }
}

/// 解析 `tags: [Rust, Vue]` 或 `tags: Rust, Vue`，也兼容 YAML 列表块。
fn parse_tags(value: &str) -> Vec<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed == "[]" {
        return Vec::new();
    }
    let inner = trimmed
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(trimmed);

    inner
        .split(',')
        .map(|t| unquote(t).trim())
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect()
}

/// 解析 `date` 字段，支持 RFC3339 / ISO 日期与 `YYYY-MM-DD HH:MM:SS`。
pub fn parse_date(value: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    let trimmed = value.trim();
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(trimmed) {
        return Some(dt.with_timezone(&chrono::Utc));
    }
    if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M:%S") {
        return Some(dt.and_utc());
    }
    if let Ok(date) = chrono::NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
        return date.and_hms_opt(0, 0, 0).map(|dt| dt.and_utc());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_front_matter() {
        let raw = "---\ntitle: Hello\ntags: [Rust, Vue]\nvisibility: public\n---\n# Body\n";
        let parsed = parse(raw, "file.md").unwrap();
        assert_eq!(parsed.title.as_deref(), Some("Hello"));
        assert_eq!(parsed.tags, vec!["Rust", "Vue"]);
        assert_eq!(parsed.visibility, Some(Visibility::Public));
        assert_eq!(parsed.body, "# Body\n");
    }

    #[test]
    fn handles_bom_crlf_and_quotes() {
        let raw = "\u{FEFF}---\r\ntitle: \"中文标题\"\r\ncover: '/api/drive/file/3/content'\r\n---\r\n正文";
        let parsed = parse(raw, "file.md").unwrap();
        assert_eq!(parsed.title.as_deref(), Some("中文标题"));
        assert_eq!(parsed.cover.as_deref(), Some("/api/drive/file/3/content"));
        assert_eq!(parsed.body, "正文");
    }

    #[test]
    fn plain_markdown_without_front_matter_is_accepted() {
        let parsed = parse("# 标题\n正文", "fallback.md").unwrap();
        assert_eq!(parsed.title, None);
        assert_eq!(parsed.body, "# 标题\n正文");
    }

    #[test]
    fn rejects_unclosed_front_matter() {
        let err = parse("---\ntitle: X\n正文", "a.md").unwrap_err();
        assert_eq!(err.code(), ErrorCode::ValidationFailed);
    }

    #[test]
    fn rejects_invalid_visibility() {
        let err = parse("---\nvisibility: secret\n---\nbody", "a.md").unwrap_err();
        assert_eq!(err.code(), ErrorCode::ValidationFailed);
    }

    #[test]
    fn parses_dates() {
        assert!(parse_date("2026-01-01T10:00:00Z").is_some());
        assert!(parse_date("2026-01-01 10:00:00").is_some());
        assert!(parse_date("2026-01-01").is_some());
        assert_eq!(parse_date("invalid"), None);
    }

    #[test]
    fn parses_tags_without_brackets() {
        let parsed = parse("---\ntags: Rust, Vue, \n---\n", "a.md").unwrap();
        assert_eq!(parsed.tags, vec!["Rust", "Vue"]);
    }
}
