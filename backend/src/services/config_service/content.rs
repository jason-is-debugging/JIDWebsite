//! 站点配置内容的字段级校验。
//!
//! 单独成文件 —— 校验规则是"字段 → 上限 / 格式"的对应表，
//! 混在 service 方法里会看不清哪些字段有哪些约束。

use crate::error::{AppError, ErrorCode};
use crate::models::SiteConfigContent;
use crate::services::{config_service::links::validate_social_links, validation};

/// 校验站点配置内容。
pub fn validate_content(content: &SiteConfigContent) -> Result<(), AppError> {
    let site_name = content.site_name.trim();

    if site_name.is_empty() {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            "站点名不能为空",
        ));
    }
    validation::validate_max_len("站点名", site_name, 64)?;

    if let Some(v) = &content.logo_url {
        validation::validate_max_len("Logo", v, 512)?;
        validation::validate_asset_url("Logo", v)?;
    }

    if let Some(v) = &content.avatar_url {
        validation::validate_max_len("头像", v, 512)?;
        validation::validate_asset_url("头像", v)?;
    }

    if let Some(v) = &content.slogan {
        // 上限 60，与界面计数器一致（契约 §1.9）
        validation::validate_max_len("Slogan", v, 60)?;
    }

    if let Some(v) = &content.seo_description {
        // 上限 160，与界面计数器一致（契约 §1.9）
        validation::validate_max_len("SEO 描述", v, 160)?;
    }

    if let Some(v) = &content.footer_copyright {
        validation::validate_max_len("页脚版权", v, 200)?;
    }

    if let Some(v) = &content.icp_number {
        validation::validate_max_len("备案号", v, 64)?;
    }

    if let Some(v) = &content.about_md {
        validation::validate_max_len("关于页正文", v, 100_000)?;
    }

    if let Some(v) = &content.email {
        // 空串等价于"不填"（前端表单清空后提交空串），不该当成格式错误。
        if !v.trim().is_empty() {
            validation::validate_max_len("邮箱", v, 128)?;
            validation::validate_email(v)?;
        }
    }

    validate_social_links(&content.social_links)?;

    validation::validate_home_count("首页展示条数", content.home.blog_count)?;
    validation::validate_home_count("首页展示条数", content.home.drive_count)?;

    Ok(())
}
