//! 统一的网盘资源 URL 解析与正文媒体地址扫描。
//!
//! 规格 §2.3 / R-02：全站网盘资源统一用一种地址形态：
//!
//! ```text
//! /api/drive/file/<node_id>/content      预览 / 内联展示
//! /api/drive/file/<node_id>/download     下载
//! ```
//!
//! 存量接口（阶段二契约）用的是复数 `/api/drive/files/<id>/...`，
//! 因此两种写法都识别；但提取出的**引用来源**统一归一化成单数规范形态，
//! 让引用扫描、权限校验、渲染改写三处复用同一个解析函数。
//!
//! 扫描时从 Markdown / HTML 常见的地址位置提取 URL：
//! `![](...)`、`<img src="...">`、`<video|audio|source src="...">`、
//! `<a href="...">`、Markdown 引用式链接 `[...]: ...`。
//! 只提取站内网盘地址，外链与相对路径原样忽略。

/// 解析出的网盘资源引用。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveUrlRef {
    /// 网盘节点 ID（正整数）。
    pub node_id: i64,
    /// 用途：内联展示还是下载。
    pub kind: DriveUrlKind,
    /// 原始地址（含 query / fragment，保持正文里的写法）。
    pub raw: String,
    /// 归一化后的规范地址（单数 `file`，不含 query / fragment）。
    pub canonical: String,
}

/// 网盘资源用途。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriveUrlKind {
    Content,
    Download,
}

/// 本站允许识别网盘 URL 的外层来源。空列表 = 只接受站内相对路径。
static ALLOWED_URL_HOSTS: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| {
    std::env::var("APP_ORIGIN")
        .unwrap_or_default()
        .split(',')
        .filter_map(|origin| {
            let trimmed = origin.trim();
            let without_scheme = trimmed
                .strip_prefix("https://")
                .or_else(|| trimmed.strip_prefix("http://"))?;
            let host = without_scheme
                .split('/')
                .next()?
                .trim()
                .to_ascii_lowercase();
            (!host.is_empty()).then_some(host)
        })
        .collect()
});

/// 解析单个网盘 URL。
///
/// 接受单数 / 复数 `file(s)`、带 query 或 fragment、绝对 `http(s)` URL
/// 中的站内路径部分；`node_id` 必须是正整数且没有额外路径段。
///
/// 绝对 URL 只认 `APP_ORIGIN` 里列出的本站域名 —— 否则外站同形路径
/// 会被误当成站内媒体并错误建立引用。
/// 解析单个网盘 URL。
pub fn parse_drive_url(input: &str) -> Option<DriveUrlRef> {
    parse_absolute_drive_url(input, &ALLOWED_URL_HOSTS)
}

/// 指定允许的本站域名列表的解析入口（纯函数，便于单测）。
fn parse_absolute_drive_url(input: &str, hosts: &[String]) -> Option<DriveUrlRef> {
    let raw = input.trim();
    if raw.is_empty() {
        return None;
    }

    // 绝对 URL 只接受与本站路径同形的部分。协议相对 `//evil.com/...` 直接拒绝。
    let path_and_query = if let Some(rest) = raw.strip_prefix("https://") {
        let (host, tail) = rest.split_once('/')?;
        allowed_host(host, hosts)?;
        format!("/{tail}")
    } else if let Some(rest) = raw.strip_prefix("http://") {
        let (host, tail) = rest.split_once('/')?;
        allowed_host(host, hosts)?;
        format!("/{tail}")
    } else if raw.starts_with('/') {
        raw.to_string()
    } else {
        return None;
    };

    let (path, _query) = path_and_query
        .split_once('?')
        .unwrap_or((&path_and_query, ""));
    let (path, _fragment) = path.split_once('#').unwrap_or((path, ""));

    let rest = path
        .strip_prefix("/api/drive/file/")
        .or_else(|| path.strip_prefix("/api/drive/files/"))?;

    let (id_part, action) = rest.split_once('/')?;
    if !id_part.chars().all(|c| c.is_ascii_digit()) || id_part.is_empty() {
        return None;
    }
    let node_id: i64 = id_part.parse().ok()?;
    if node_id < 1 {
        return None;
    }

    let kind = match action {
        "content" => DriveUrlKind::Content,
        "download" => DriveUrlKind::Download,
        _ => return None,
    };

    Some(DriveUrlRef {
        node_id,
        kind,
        raw: raw.to_string(),
        canonical: format!("/api/drive/file/{node_id}/{}", kind.as_str()),
    })
}

fn allowed_host(host: &str, hosts: &[String]) -> Option<()> {
    let host = match host.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => h,
        _ => host,
    };
    let host = host.trim().to_ascii_lowercase();
    hosts.iter().any(|h| h.as_str() == host).then_some(())
}

impl DriveUrlKind {
    pub fn as_str(self) -> &'static str {
        match self {
            DriveUrlKind::Content => "content",
            DriveUrlKind::Download => "download",
        }
    }
}

/// 扫描正文里所有指向网盘文件的地址，按节点 ID 去重（保持首次出现顺序）。
pub fn scan_drive_urls(content: &str) -> Vec<DriveUrlRef> {
    let mut found: Vec<DriveUrlRef> = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for url in extract_candidate_urls(content) {
        if let Some(parsed) = parse_drive_url(&url) {
            if seen.insert(parsed.node_id) {
                found.push(parsed);
            }
        }
    }

    found
}

/// 提取 Markdown / HTML 中可能出现资源地址的候选串。
fn extract_candidate_urls(content: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = content;

    while let Some(idx) = rest.find(['(', '"', '\'', '<']) {
        let marker = rest.as_bytes()[idx] as char;
        let after = &rest[idx + 1..];

        // 只处理前缀确实像资源位置的片段，避免把普通正文里的 URL 也算进引用。
        let is_url_context = match marker {
            '(' => before_is_image_or_link(&rest[..idx]),
            '"' | '\'' => before_is_attribute(&rest[..idx]),
            '<' => before_is_attribute(&rest[..idx]),
            _ => false,
        };

        if is_url_context {
            let end = after
                .find(|c: char| c == marker || c.is_whitespace() || c == '>')
                .unwrap_or(after.len());
            let candidate = after[..end].trim().trim_end_matches(')');
            if !candidate.is_empty() {
                out.push(candidate.to_string());
            }
        }

        rest = after;
    }

    // Markdown 引用式定义：`[ref]: /api/drive/file/12/content`
    for line in content.lines() {
        if let Some((left, right)) = line.split_once(':') {
            if left.trim_start().starts_with('[') && left.trim_end().ends_with(']') {
                let url = right.split_whitespace().next().unwrap_or_default();
                if !url.is_empty() {
                    out.push(url.trim_matches(['<', '>']).to_string());
                }
            }
        }
    }

    out
}

/// 判断 `(` 之前是不是 Markdown 图片 / 链接语法。
fn before_is_image_or_link(prefix: &str) -> bool {
    let trimmed = prefix.trim_end();
    trimmed.ends_with("!") || trimmed.ends_with("]")
}

/// 判断引号 / `<` 之前是不是 `src=` / `href=` 属性。
fn before_is_attribute(prefix: &str) -> bool {
    let lower = prefix.to_ascii_lowercase();
    let trimmed = lower.trim_end();
    trimmed.ends_with("src=")
        || trimmed.ends_with("href=")
        || trimmed.ends_with("src =")
        || trimmed.ends_with("href =")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_canonical_singular_urls() {
        let url = parse_drive_url("/api/drive/file/12/content").expect("应当能解析");
        assert_eq!(url.node_id, 12);
        assert_eq!(url.kind, DriveUrlKind::Content);
        assert_eq!(url.canonical, "/api/drive/file/12/content");
    }

    #[test]
    fn parses_legacy_plural_urls_and_normalizes_to_singular() {
        let url = parse_drive_url("/api/drive/files/12/download").expect("应当能解析");
        assert_eq!(url.node_id, 12);
        assert_eq!(url.kind, DriveUrlKind::Download);
        assert_eq!(url.canonical, "/api/drive/file/12/download");
    }

    #[test]
    fn parses_query_and_fragment() {
        let url = parse_drive_url("/api/drive/files/9/content?t=123#top").expect("应当能解析");
        assert_eq!(url.node_id, 9);
        assert_eq!(url.kind, DriveUrlKind::Content);
        assert_eq!(url.canonical, "/api/drive/file/9/content");
        assert!(url.raw.contains("?t=123"));
    }

    #[test]
    fn parses_absolute_http_url_with_site_path() {
        // APP_ORIGIN 在单元测试进程里通常未设置 —— 直接用纯函数注入，不依赖环境变量。
        let hosts = vec!["jid.example.com".to_string()];
        let input = "https://jid.example.com/api/drive/file/7/content";
        let parsed = parse_absolute_drive_url(input, &hosts);
        assert!(parsed.is_some(), "本站域名的绝对地址应当能解析：{input}");
        assert_eq!(parsed.expect("刚刚断言有值").node_id, 7);
        assert!(parse_absolute_drive_url(
            "https://other.example.com/api/drive/file/7/content",
            &hosts,
        )
        .is_none());
    }

    #[test]
    fn rejects_non_drive_urls() {
        for input in [
            "",
            "/api/site-assets/logo.png",
            "https://cdn.example.com/api/drive/file/7/content",
            "//example.com/api/drive/file/7/content",
            "/api/drive/file/0/content",
            "/api/drive/file/-1/content",
            "/api/drive/file/abc/content",
            "/api/drive/file/7/preview",
            "/api/drive/file/7",
            "/api/drive/file/7/content/extra",
            "javascript:alert(1)",
        ] {
            assert!(
                parse_drive_url(input).is_none(),
                "不该把 {input:?} 识别成网盘地址"
            );
        }
    }

    #[test]
    fn scans_markdown_images_and_links_with_dedup() {
        let md = r#"
![图1](/api/drive/file/12/content)
![图2](/api/drive/files/12/content?foo=bar)
[下载](/api/drive/files/13/download)
![外链](https://cdn.example.com/a.png)
"#;
        let refs = scan_drive_urls(md);
        let ids: Vec<i64> = refs.iter().map(|r| r.node_id).collect();
        assert_eq!(
            ids,
            vec![12, 13],
            "同一节点多次引用应去重，且保持首次出现顺序"
        );
        assert_eq!(refs[1].kind, DriveUrlKind::Download);
    }

    #[test]
    fn scans_html_attributes_and_reference_definitions() {
        let md = r#"
<img src="/api/drive/files/3/content" alt="a">
<video src="/api/drive/file/4/content"></video>
<a href="/api/drive/file/5/download">dl</a>
[ref]: /api/drive/file/6/content
"#;
        let ids: Vec<i64> = scan_drive_urls(md).iter().map(|r| r.node_id).collect();
        assert_eq!(ids, vec![3, 4, 5, 6]);
    }

    #[test]
    fn ignores_plain_text_urls_outside_markup() {
        // 纯正文里贴的地址不构成媒体引用
        let md = "访问 /api/drive/file/12/content 查看";
        assert!(scan_drive_urls(md).is_empty());
    }
}
