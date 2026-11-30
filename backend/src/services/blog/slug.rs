//! slug 的生成、校验与冲突处理。
//!
//! 契约：访客侧 §1.5 / 需求 §2.5.4。
//!
//! ⚠️ **自动生成与手填是两回事**：
//!
//! | 来源 | 冲突时 | 理由 |
//! | --- | --- | --- |
//! | 自动生成 | **加数字后缀**（`tech` → `tech-2`） | 自动生成的地址没有人工意图 |
//! | 手填 | **报错，不自动改写** | 手填说明管理员有明确意图。静默改掉会让管理员不知道为什么链接变了 |
//!
//! 手填的纯数字 slug 直接报错 `10003` —— 详情接口 `{id_or_slug}`
//! 靠"是否全数字"区分 id 与 slug，纯数字会让路由有歧义。
//! **分类与标签的 slug 允许纯数字** —— 它们只按 slug 查询，没有这个歧义。

use crate::error::{AppError, AppResult, ErrorCode};
use crate::models::blog::slug;

/// 校验并规范化手填的 slug。
///
/// **不自动改写冲突的 slug** —— 只校验格式与纯数字规则。
pub fn validate_manual(value: &str) -> AppResult<String> {
    let trimmed = value.trim().to_string();

    if trimmed.is_empty() {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            "别名不能为空",
        ));
    }

    if !slug::is_valid_format(&trimmed) {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            format!(
                "别名「{trimmed}」不合法：只能包含小写字母、数字和连字符，长度不超过 {}",
                slug::MAX_LEN
            ),
        ));
    }

    // 文章 slug 不能是纯数字（分类 / 标签可以）。
    if slug::is_all_digits(&trimmed) {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            format!("别名「{trimmed}」不能是纯数字"),
        ));
    }

    Ok(trimmed)
}

/// 校验分类 / 标签的 slug。**允许纯数字**。
pub fn validate_taxonomy_slug(value: &str) -> AppResult<String> {
    let trimmed = value.trim().to_string();

    if trimmed.is_empty() {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            "别名不能为空",
        ));
    }

    if !slug::is_valid_format(&trimmed) {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            format!(
                "别名「{trimmed}」不合法：只能包含小写字母、数字和连字符，长度不超过 {}",
                slug::MAX_LEN
            ),
        ));
    }

    Ok(trimmed)
}

/// 生成自动 slug。
///
/// 生成不出（标题全是中文 / 符号）时返回 `None` —— 要求手填，
/// 不生成 `section-1` 这种无意义的串。
pub fn auto_generate(title: &str) -> Option<String> {
    slug::generate(title).map(|s| slug::prefix_if_digits(&s))
}

/// 找一个没被占用的自动 slug。
///
/// 从基础串开始，冲突就加 `-2`、`-3`……
///
/// ⚠️ **只在自动生成时调用** —— 手填的 slug 走 `validate_manual`，
/// 冲突时报错而不是换个名字。
pub async fn find_available_auto_slug(
    repo: &crate::repositories::sqlx::SqlxBlogRepository,
    base: &str,
) -> AppResult<String> {
    let base = slug::prefix_if_digits(base);

    if repo.find_article_by_slug(&base).await?.is_none() {
        return Ok(base);
    }

    // 从 2 开始 —— `tech` 已占用，下一个可用的是 `tech-2`。
    for suffix in 2..1000u32 {
        let candidate = slug::with_suffix(&base, suffix);
        if repo.find_article_by_slug(&candidate).await?.is_none() {
            return Ok(candidate);
        }
    }

    // 1000 个后缀都用完了 —— 极不可能，但要有出口。
    Err(AppError::business_with(
        ErrorCode::SlugConflict,
        "别名无法自动生成，请手动指定一个",
    ))
}

/// 找一个没被占用的分类 slug。
pub async fn find_available_category_slug(
    repo: &crate::repositories::sqlx::SqlxBlogRepository,
    base: &str,
) -> AppResult<String> {
    if repo.find_category_by_slug(base).await?.is_none() {
        return Ok(base.to_string());
    }

    for suffix in 2..1000u32 {
        let candidate = slug::with_suffix(base, suffix);
        if repo.find_category_by_slug(&candidate).await?.is_none() {
            return Ok(candidate);
        }
    }

    Err(AppError::business_with(
        ErrorCode::SlugConflict,
        "别名无法自动生成，请手动指定一个",
    ))
}

/// 找一个没被占用的标签 slug。
pub async fn find_available_tag_slug(
    repo: &crate::repositories::sqlx::SqlxBlogRepository,
    base: &str,
) -> AppResult<String> {
    if repo.find_tag_by_slug(base).await?.is_none() {
        return Ok(base.to_string());
    }

    for suffix in 2..1000u32 {
        let candidate = slug::with_suffix(base, suffix);
        if repo.find_tag_by_slug(&candidate).await?.is_none() {
            return Ok(candidate);
        }
    }

    Err(AppError::business_with(
        ErrorCode::SlugConflict,
        "别名无法自动生成，请手动指定一个",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_slug_accepts_valid_format() {
        assert_eq!(validate_manual("tech").unwrap(), "tech");
        assert_eq!(validate_manual("  tech-2  ").unwrap(), "tech-2");
    }

    #[test]
    fn manual_slug_rejects_uppercase() {
        let err = validate_manual("Tech").unwrap_err();
        assert_eq!(err.code(), ErrorCode::ValidationFailed);
    }

    #[test]
    fn manual_slug_rejects_underscore() {
        let err = validate_manual("tech_notes").unwrap_err();
        assert_eq!(err.code(), ErrorCode::ValidationFailed);
    }

    #[test]
    fn manual_slug_rejects_all_digits_for_articles() {
        // 纯数字 slug 会让 {id_or_slug} 路由有歧义
        let err = validate_manual("123").unwrap_err();
        assert_eq!(err.code(), ErrorCode::ValidationFailed);
        assert!(err.public_message().contains("纯数字"));
    }

    #[test]
    fn taxonomy_slug_allows_all_digits() {
        // 分类 / 标签只按 slug 查询，没有路由歧义
        assert_eq!(validate_taxonomy_slug("123").unwrap(), "123");
    }

    #[test]
    fn manual_slug_rejects_empty() {
        assert!(validate_manual("").is_err());
        assert!(validate_manual("   ").is_err());
    }

    #[test]
    fn manual_slug_rejects_over_length() {
        let long = "a".repeat(65);
        assert!(validate_manual(&long).is_err());
    }

    #[test]
    fn auto_generation_prefixes_digit_only_slugs() {
        assert_eq!(auto_generate("123").unwrap(), "post-123");
        assert_eq!(auto_generate("Tech").unwrap(), "tech");
    }

    #[test]
    fn auto_generation_fails_for_non_latin_titles() {
        assert_eq!(auto_generate("技术分享"), None);
    }
}
