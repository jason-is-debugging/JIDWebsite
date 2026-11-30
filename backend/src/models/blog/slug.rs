//! slug 生成与校验的规则。
//!
//! 契约：数据模型 §2.6。

/// slug 长度上限。
pub const MAX_LEN: usize = 64;

/// 字符集：小写字母、数字、`-`。
pub fn is_valid_format(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_LEN
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// 是否是纯数字串。
pub fn is_all_digits(value: &str) -> bool {
    !value.is_empty() && value.chars().all(|c| c.is_ascii_digit())
}

/// 由标题生成基础 slug。
///
/// 转小写 → 非字母数字换 `-` → 去首尾 `-` → 折叠连续 `-` → 截断到 64 字符。
/// **生成后为空就返回 `None`** —— 全中文或全符号的标题要求手填别名，
/// 不生成 `section-1` 这种无意义的串（需求 §2.5.4）。
pub fn generate(title: &str) -> Option<String> {
    let lowered = title.trim().to_ascii_lowercase();
    let mut out = String::with_capacity(lowered.len());
    let mut last_dash = true; // 开头不留 `-`

    for ch in lowered.chars() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
            out.push(ch);
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }

    let trimmed = out.trim_end_matches('-');
    if trimmed.is_empty() {
        return None;
    }

    Some(trimmed.chars().take(MAX_LEN).collect())
}

/// 为自动生成的 slug 补 `post-` 前缀（纯数字时用）。
///
/// **只有自动生成走这条路** —— 手填的纯数字 slug 直接报错 `10003`。
pub fn prefix_if_digits(value: &str) -> String {
    if is_all_digits(value) {
        format!("post-{value}")
    } else {
        value.to_string()
    }
}

/// 给基础串加数字后缀，直到不超过长度上限。
///
/// `tech` → `tech-2` → `tech-3`…… 自动生成的地址**没有人工意图**，
/// 加后缀是最省事且不违背意图的做法。
pub fn with_suffix(base: &str, suffix: u32) -> String {
    let suffix = format!("-{suffix}");
    // 后缀本身占长度，基础串要相应截断，否则会超过 64 字符上限。
    let keep = MAX_LEN.saturating_sub(suffix.chars().count());
    let head: String = base.chars().take(keep).collect();
    format!("{}{}", head.trim_end_matches('-'), suffix)
}
