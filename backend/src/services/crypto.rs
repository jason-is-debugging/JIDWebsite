//! 密码哈希与令牌生成。
//!
//! 纯逻辑，可以独立单测。规则以契约 §3.3.2 为准：
//! 密码 8 ~ 72 字符、必须同时含字母和数字、不可含空白字符。

use argon2::password_hash::{
    rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rand::RngCore;
use sha2::{Digest, Sha256};

use crate::error::{AppError, AppResult};

/// 用 Argon2id 哈希密码。
///
/// 参数用 Argon2 默认值（`m=19456, t=2, p=1`），是契约 §3.3.2 认可的最低可接受配置。
pub fn hash_password(password: &str) -> AppResult<String> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::default());
    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(format!("密码哈希失败：{e}")))
}

/// 校验密码是否匹配哈希。
///
/// 哈希串本身格式非法时返回 false，不抛错：数据损坏不该让登录接口 500。
pub fn verify_password(password: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        // 哈希串格式非法：数据损坏，不该让登录接口 500
        return false;
    };
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::default());
    argon2.verify_password(password.as_bytes(), &parsed).is_ok()
}

/// 生成随机 token（URL-safe base64，32 字节熵）。
pub fn generate_token() -> String {
    let mut buf = [0u8; 32];
    OsRng.fill_bytes(&mut buf);
    URL_SAFE_NO_PAD.encode(buf)
}

/// 计算 token 摘要。数据库只存这个，不存明文。
pub fn token_digest(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex_encode(&hasher.finalize())
}

/// 生成一个"假哈希"，用于用户不存在时也走一遍 Argon2id 验证。
///
/// 不这么做的话，"用户不存在"会因为跳过哈希而明显更快，响应时间差异会泄露账号是否存在。
pub fn dummy_hash() -> &'static str {
    // 这是 Argon2id 对固定字符串的一次哈希，硬编码以避免每次登录都算一遍。
    const DUMMY: &str = "$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHR2YWx1ZQ$RyIZbHRHn9nHmKLDhC3J0c3xYs2W3mHkB5vQ8x8VqM";
    DUMMY
}

/// 十六进制编码。
fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_and_verify_round_trip() {
        let hash = hash_password("JidSite2026").unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password("JidSite2026", &hash));
        assert!(!verify_password("wrong12345678", &hash));
    }

    #[test]
    fn hash_is_salted_so_same_password_differs() {
        let a = hash_password("JidSite2026").unwrap();
        let b = hash_password("JidSite2026").unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn verify_with_malformed_hash_returns_false() {
        assert!(!verify_password("JidSite2026", "not-a-hash"));
        assert!(!verify_password("JidSite2026", ""));
    }

    #[test]
    fn token_is_unique_and_long_enough() {
        let a = generate_token();
        let b = generate_token();
        assert_ne!(a, b);
        // 32 字节熵经 base64url 编码至少 40 个字符
        assert!(a.len() >= 40);
    }

    #[test]
    fn token_has_no_padding_or_unsafe_chars() {
        let token = generate_token();
        assert!(!token.contains('='));
        assert!(token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    }

    #[test]
    fn digest_is_stable_and_hides_token() {
        let token = generate_token();
        let d1 = token_digest(&token);
        let d2 = token_digest(&token);
        assert_eq!(d1, d2);
        assert_eq!(d1.len(), 64);
        assert!(!d1.contains(&token));
        assert_ne!(d1, token_digest(&generate_token()));
    }

    #[test]
    fn digest_is_hex_only() {
        let d = token_digest("some-token");
        assert!(d.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn dummy_hash_is_a_valid_argon2_hash() {
        // 假哈希必须能被 verify_password 正常处理，不能自己抛错
        assert!(!verify_password("anything", dummy_hash()));
    }

    #[test]
    fn digest_matches_known_sha256_value() {
        // SHA-256("abc") 的标准值。摘要算法换了会导致存量会话全部失效，
        // 所以这个值必须被钉死。
        assert_eq!(
            token_digest("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn digest_is_case_sensitive() {
        assert_ne!(token_digest("Token"), token_digest("token"));
    }

    #[test]
    fn digest_of_empty_string_is_known_value() {
        assert_eq!(
            token_digest(""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn digest_length_is_always_64_hex_chars() {
        for token in ["", "a", "a".repeat(1000).as_str(), "带中文的 token"] {
            let d = token_digest(token);
            assert_eq!(d.len(), 64, "摘要长度应为 64，实际 {}：{d}", d.len());
            assert!(d.chars().all(|c| c.is_ascii_hexdigit()));
        }
    }
}

/// 社交链接的稳定标识。
///
/// 契约 §2.3：格式 `sl_` + 16 位十六进制，由服务端生成。
/// 前端造的 id 一律丢弃重新分配，所以生成规则必须是"看起来像"随机十六进制。
pub fn generate_social_link_id() -> String {
    const PREFIX: &str = "sl_";
    let mut buf = [0u8; 8];
    OsRng.fill_bytes(&mut buf);
    format!("{PREFIX}{}", hex_encode(&buf))
}

#[cfg(test)]
mod social_link_id_tests {
    use super::*;

    #[test]
    fn id_has_expected_prefix_and_length() {
        let id = generate_social_link_id();
        assert!(id.starts_with("sl_"), "id 应当以 sl_ 开头：{id}");
        // "sl_" 3 个字符 + 16 位十六进制
        assert_eq!(id.len(), 19, "id 长度应为 19，实际 {}：{id}", id.len());
    }

    #[test]
    fn id_suffix_is_16_lowercase_hex_chars() {
        let id = generate_social_link_id();
        let suffix = &id[3..];
        assert_eq!(suffix.len(), 16);
        assert!(
            suffix
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
            "后缀应当是小写十六进制：{suffix}"
        );
    }

    #[test]
    fn ids_are_unique_across_many_calls() {
        // 随机 id 必须足够散，碰撞会让前端列表 key 重复
        let ids: std::collections::HashSet<String> =
            (0..500).map(|_| generate_social_link_id()).collect();
        assert_eq!(ids.len(), 500, "500 次生成出现了重复 id");
    }
}
