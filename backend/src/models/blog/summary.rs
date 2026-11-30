//! 摘要的自动截取规则。
//!
//! 契约：数据模型 §2.6。

/// 自动截取的字数上限。
pub const AUTO_LEN: usize = 150;

/// 从 Markdown 正文截取纯文本摘要。
pub fn auto_extract(content_md: &str) -> String {
    let plain = strip_markdown(content_md);
    let trimmed = plain.trim();
    trimmed.chars().take(AUTO_LEN).collect()
}

/// 剥掉 Markdown 标记，取纯文本。
///
/// 剥的东西：代码围栏与代码块、行内代码、标题井号、引用与列表前缀、
/// 强调符号、链接语法（保留文字部分）、图片、HTML 标签。
pub fn strip_markdown(content_md: &str) -> String {
    let mut out = String::with_capacity(content_md.len());
    let mut in_fence = false;

    for line in content_md.lines() {
        let trimmed = line.trim_start();

        // 代码围栏：整块跳过。
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }

        let mut cleaned = strip_inline(line);
        cleaned = cleaned.trim_start().to_string();

        // 行首的标题井号 / 引用 / 列表符号。
        let cleaned = cleaned
            .trim_start_matches('#')
            .trim_start_matches('>')
            .trim_start_matches(['-', '*', '+'])
            .trim_start();

        if cleaned.is_empty() {
            out.push('\n');
            continue;
        }
        out.push_str(cleaned);
        out.push('\n');
    }

    out
}

/// 剥掉行内的强调符号、行内代码、链接与图片、HTML 标签。
fn strip_inline(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];

        match c {
            // 行内代码：整段跳过内容，保留一个空格分隔。
            '`' => {
                i += 1;
                while i < chars.len() && chars[i] != '`' {
                    i += 1;
                }
                // 跳过收尾的反引号
                if i < chars.len() {
                    i += 1;
                }
                out.push(' ');
            }
            // 强调 / 删除线：直接跳过符号本身。
            '*' | '_' | '~' => {
                i += 1;
            }
            // HTML 标签：整段跳过。
            '<' => {
                while i < chars.len() && chars[i] != '>' {
                    i += 1;
                }
                if i < chars.len() {
                    i += 1;
                }
            }
            // 链接 / 图片：`[文字](url)` 保留文字，丢掉 URL。
            '[' => {
                let mut depth = 0;
                let text_start = i + 1;
                let mut text_end = text_start;
                while i < chars.len() {
                    if chars[i] == '[' {
                        depth += 1;
                    } else if chars[i] == ']' {
                        depth -= 1;
                        if depth == 0 {
                            text_end = i;
                            break;
                        }
                    }
                    i += 1;
                }
                // 找到匹配的 `]`，把文字部分抄进结果。
                out.extend(&chars[text_start..text_end]);
                // 跳过 `](...)` 部分 —— URL 不进摘要。
                if i < chars.len() {
                    i += 1;
                    if i < chars.len() && chars[i] == '(' {
                        while i < chars.len() && chars[i] != ')' {
                            i += 1;
                        }
                        if i < chars.len() {
                            i += 1;
                        }
                    }
                }
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }

    out
}
