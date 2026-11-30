//! 访客身份的归一化与哈希。
//!
//! **纯逻辑，不碰数据库** —— 抽成独立模块是为了能单独测。
//! 契约：数据模型 §2.5.2。

use sha2::{Digest, Sha256};

/// 归一化 IP（数据模型 §2.5.2）。
///
/// 三条硬性要求：
///
/// 1. IPv4-mapped IPv6 必须剥掉前缀（`::ffff:192.168.1.5` → `192.168.1.5`）——
///    不归一化的话 IPv6 访客每次刷新的哈希都可能变，去重完全失效。
/// 2. IPv4 去前导零（`192.168.001.005` → `192.168.1.5`）。
/// 3. 拿不到 IP 时用固定占位串 `unknown`。
pub fn normalize_ip(raw: &str) -> String {
    let trimmed = raw.trim();

    if trimmed.is_empty() {
        return "unknown".to_string();
    }

    // 剥掉 IPv4-mapped IPv6 前缀。
    let v4_mapped_prefix = "::ffff:";
    let lower = trimmed.to_ascii_lowercase();
    let candidate = if let Some(rest) = lower.strip_prefix(v4_mapped_prefix) {
        rest.to_string()
    } else {
        lower
    };

    // IPv4：去掉每段的前导零。
    if candidate.contains('.') && candidate.split('.').all(|s| s.chars().all(|c| c.is_ascii_digit())) {
        let normalized = candidate
            .split('.')
            .map(|segment| segment.trim_start_matches('0'))
            .map(|segment| {
                if segment.is_empty() {
                    "0"
                } else {
                    segment
                }
            })
            .collect::<Vec<_>>()
            .join(".");
        return normalized;
    }

    // IPv6：统一小写、去最长的 `0` 段。
    if candidate.contains(':') {
        return compress_ipv6(&candidate);
    }

    candidate
}

/// 压缩 IPv6：去最长的 `0` 段。
///
/// ⚠️ **不能只靠 `split_once("::")`** —— 完整写法
/// `2001:0db8:0000:0000:0000:0000:0000:0001` 里没有 `::`，
/// 但它和 `2001:db8::1` 是同一个地址。规范化必须把两种写法归一，
/// 否则同一台机器换个写法哈希就变了，去重失效。
///
/// 所以这里是：先拆成 8 段（不足的补 0），再找最长的连续零段压缩成 `::`。
fn compress_ipv6(value: &str) -> String {
    // 先把已有的 `::` 展开成完整的 8 段。
    let (head, tail) = match value.split_once("::") {
        Some((h, t)) => (h, Some(t)),
        None => (value, None),
    };

    let head_parts: Vec<&str> = if head.is_empty() {
        Vec::new()
    } else {
        head.split(':').collect()
    };

    let tail_parts: Vec<&str> = match tail {
        Some(t) => t.split(':').filter(|p| !p.is_empty()).collect(),
        None => Vec::new(),
    };

    let mut groups: Vec<String> = head_parts.iter().map(|s| s.to_string()).collect();
    if tail.is_some() {
        let missing = 8usize.saturating_sub(groups.len() + tail_parts.len());
        groups.extend(std::iter::repeat("0".to_string()).take(missing));
        groups.extend(tail_parts.iter().map(|s| s.to_string()));
    } else {
        // 没有 `::` —— 补齐到 8 段。
        while groups.len() < 8 {
            groups.push("0".to_string());
        }
    }
    groups.truncate(8);

    // 每段去掉前导零（`0db8` → `db8`，`0000` → `0`）。
    //
    // ⚠️ **全零段保留一个 `0`** —— 空串会让 `::` 附近的边界判断出错。
    let groups: Vec<String> = groups
        .into_iter()
        .map(|g| {
            let trimmed = g.trim_start_matches('0');
            if trimmed.is_empty() {
                "0".to_string()
            } else {
                trimmed.to_string()
            }
        })
        .collect();

    // 找最长的连续零段。**只压一段** —— IPv6 的规范表示法只允许一处 `::`。
    let mut best_start = usize::MAX;
    let mut best_len = 0usize;
    let mut cur_start = usize::MAX;
    let mut cur_len = 0usize;

    for (i, g) in groups.iter().enumerate() {
        if g == "0" {
            if cur_start == usize::MAX {
                cur_start = i;
                cur_len = 0;
            }
            cur_len += 1;
            if cur_len > best_len {
                best_len = cur_len;
                best_start = cur_start;
            }
        } else {
            cur_start = usize::MAX;
            cur_len = 0;
        }
    }

    // 零段长度 < 2 不压 —— `1::` 这种只有一个零的没必要，
    // 而且压了反而不符合多数实现器的输出。
    if best_len < 2 {
        return groups.join(":");
    }

    let head_part = groups[..best_start].join(":");
    let tail_part = groups[best_start + best_len..].join(":");
    format!("{head_part}::{tail_part}")
}

/// IP 哈希：sha256(salt + ':' + ip) 的前 16 字节（32 字符）。
pub fn ip_hash(salt: &str, normalized_ip: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(salt.as_bytes());
    hasher.update(b":");
    hasher.update(normalized_ip.as_bytes());
    let digest = hasher.finalize();
    digest[..16].iter().map(|b| format!("{b:02x}")).collect()
}

/// 访客哈希：sha256(cookie + '|' + ip_hash)。
///
/// **组合后再哈希** —— 合成一个哈希后，"任一因子不同即算新访问"
/// 直接就是"哈希不同"，数据库的主键约束直接兜住。
pub fn visitor_hash(cookie_value: &str, ip_hash_hex: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(cookie_value.as_bytes());
    hasher.update(b"|");
    hasher.update(ip_hash_hex.as_bytes());
    hasher.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// 生成访客 cookie 值。**32 字节随机数的十六进制串（64 字符）**。
///
/// ⚠️ **必须是 64 字符** —— 数据模型 §2.5.1 明确写了"32 字节随机数的
/// 十六进制串（64 字符）"。UUID 的 `simple()` 形式只有 16 字节（32 字符），
/// 熵少一半，用 `Uuid::new_v4().as_bytes()` 再拼一个 UUID 凑够 32 字节。
pub fn generate_cookie_value() -> String {
    let mut bytes = [0u8; 32];
    // 两个 UUID = 32 字节。UUID v4 的 122 位随机性 × 2 ≈ 244 位 —— 足够。
    bytes[..16].copy_from_slice(uuid::Uuid::new_v4().as_bytes());
    bytes[16..].copy_from_slice(uuid::Uuid::new_v4().as_bytes());

    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_plain_ipv4() {
        assert_eq!(normalize_ip("192.168.1.5"), "192.168.1.5");
    }

    #[test]
    fn strips_ipv4_mapped_ipv6_prefix() {
        // 同一台机器的不同 IP 形式 —— 不归一化的话去重完全失效
        assert_eq!(normalize_ip("::ffff:192.168.1.5"), "192.168.1.5");
        assert_eq!(normalize_ip("::FFFF:192.168.1.5"), "192.168.1.5");
    }

    #[test]
    fn strips_ipv4_leading_zeros() {
        assert_eq!(normalize_ip("192.168.001.005"), "192.168.1.5");
    }

    #[test]
    fn empty_ip_becomes_unknown_placeholder() {
        // 拿不到信息不等于不该计数
        assert_eq!(normalize_ip(""), "unknown");
        assert_eq!(normalize_ip("   "), "unknown");
    }

    #[test]
    fn ipv6_is_lowercased_and_compressed() {
        let normalized = normalize_ip("2001:0DB8:0000:0000:0000:0000:0000:0001");
        assert_eq!(normalized, "2001:db8::1");
    }

    #[test]
    fn ipv4_and_mapped_ipv6_normalize_identically() {
        assert_eq!(
            normalize_ip("::ffff:192.168.001.005"),
            normalize_ip("192.168.1.5")
        );
    }

    #[test]
    fn ip_hash_is_32_hex_chars_and_salt_dependent() {
        let a = ip_hash("salt-a", "192.168.1.5");
        let b = ip_hash("salt-b", "192.168.1.5");
        assert_eq!(a.len(), 32);
        assert_ne!(a, b, "不同盐必须产出不同哈希");
        assert_eq!(a, ip_hash("salt-a", "192.168.1.5"), "同盐同 IP 必须稳定");
    }

    #[test]
    fn visitor_hash_is_64_hex_chars() {
        let hash = visitor_hash("cookie-value", "ip-hash");
        assert_eq!(hash.len(), 64);
        assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn visitor_hash_changes_when_either_factor_changes() {
        let base = visitor_hash("cookie-a", "ip-1");
        // cookie 变了
        assert_ne!(base, visitor_hash("cookie-b", "ip-1"));
        // IP 变了
        assert_ne!(base, visitor_hash("cookie-a", "ip-2"));
    }

    #[test]
    fn cookie_value_is_64_hex_chars() {
        let value = generate_cookie_value();
        assert_eq!(value.len(), 64);
        assert!(value.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(value, generate_cookie_value(), "每次生成都应不同");
    }
}
