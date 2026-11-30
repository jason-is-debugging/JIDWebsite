//! 字数与阅读时长统计。
//!
//! 契约：数据模型 §2.6。

use super::summary::strip_markdown;

/// 每分钟阅读字数。
pub const READING_SPEED: usize = 300;

/// 统计正文纯文本的字数。
pub fn count(content_md: &str) -> usize {
    let plain = strip_markdown(content_md);
    let mut count = 0usize;
    let mut in_word = false;

    for ch in plain.chars() {
        if ch.is_ascii_alphanumeric() {
            // 连续的 ASCII 字母数字算一个"词"。
            if !in_word {
                count += 1;
                in_word = true;
            }
        } else if ch.is_ascii() {
            in_word = false;
        } else if !ch.is_whitespace() {
            // 非 ASCII 的字符（中文、日文等）每个算一个字。
            count += 1;
            in_word = false;
        } else {
            in_word = false;
        }
    }

    count
}

/// 预计阅读分钟数。**最小值 1** —— 后端不返回 0。
pub fn reading_minutes(content_md: &str) -> i64 {
    let words = count(content_md);
    let minutes = words.div_ceil(READING_SPEED);
    minutes.max(1) as i64
}
