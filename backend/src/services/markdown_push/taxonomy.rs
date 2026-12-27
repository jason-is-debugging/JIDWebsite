//! 本地 Markdown 推送辅助：分类与标签按名称匹配。

use crate::error::AppResult;
use crate::models::blog::TagColor;
use crate::repositories::sqlx::{NewCategory, NewTag, SqlxBlogRepository};

use super::types::TaxonomyMissingStrategy;

/// 按 ID 或名称匹配分类；匹配不到按策略决定是否新建。
pub async fn resolve_category(
    repo: &SqlxBlogRepository,
    category_id: Option<i64>,
    name: Option<&str>,
    strategy: TaxonomyMissingStrategy,
    warnings: &mut Vec<String>,
) -> AppResult<Option<i64>> {
    if let Some(id) = category_id {
        return Ok(Some(id));
    }
    let Some(name) = name.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };

    if let Some(found) = repo.find_category_by_name(name).await? {
        return Ok(Some(found.id));
    }
    if strategy == TaxonomyMissingStrategy::Skip {
        warnings.push(format!("未找到分类「{name}」，已跳过"));
        return Ok(None);
    }

    let base = crate::models::blog::slug::generate(name)
        .map(|s| crate::models::blog::slug::prefix_if_digits(&s))
        .unwrap_or_else(|| "category".to_string());
    let slug = crate::services::blog::slug::find_available_category_slug(repo, &base).await?;
    let id = repo
        .insert_category(&NewCategory {
            name: name.to_string(),
            slug,
            description: None,
            sort_order: 0,
            cover_node_id: None,
        })
        .await?;
    Ok(Some(id))
}

/// 按名称匹配标签；匹配不到按策略决定是否新建。
pub async fn resolve_tags(
    repo: &SqlxBlogRepository,
    names: &[String],
    strategy: TaxonomyMissingStrategy,
    warnings: &mut Vec<String>,
) -> AppResult<Vec<i64>> {
    let mut ids = Vec::new();
    for name in names {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            continue;
        }
        let found = repo.find_tags_by_name(trimmed).await?;
        if let Some(tag) = found.first() {
            if !ids.contains(&tag.id) {
                ids.push(tag.id);
            }
            continue;
        }
        if strategy == TaxonomyMissingStrategy::Skip {
            warnings.push(format!("未找到标签「{trimmed}」，已跳过"));
            continue;
        }

        let base = crate::models::blog::slug::generate(trimmed)
            .map(|s| crate::models::blog::slug::prefix_if_digits(&s))
            .unwrap_or_else(|| "tag".to_string());
        let slug = crate::services::blog::slug::find_available_tag_slug(repo, &base).await?;
        let id = repo
            .insert_tag(&NewTag {
                name: trimmed.to_string(),
                slug,
                color: TagColor::Default,
            })
            .await?;
        ids.push(id);
    }
    let mut seen = std::collections::HashSet::new();
    Ok(ids.into_iter().filter(|id| seen.insert(*id)).collect())
}
