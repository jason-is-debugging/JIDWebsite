//! 本地 Markdown 推送的业务逻辑（P 系列）。
//!
//! 解析 → 确认页 → 按冲突策略入库。分类 / 标签按名称匹配，
//! 匹配不到按 `TaxonomyMissingStrategy` 决定新建还是跳过。
//! 正文中的网盘图片在文章入库后由 `MediaRefService` 统一建立引用关系。

use crate::error::{AppError, AppResult, ErrorCode};
use crate::models::blog::{ArticleSource, Visibility};
use crate::repositories::sqlx::{blog::common, NewArticle};
use crate::services::blog::BlogService;
use crate::services::{blog::slug as blog_slug, drive_url};

use super::front_matter::{parse, parse_date};
use super::types::{
    ConflictStrategy, ParsedMarkdownPreview, PublishMarkdownParams, PublishMarkdownResult,
    SlugConflictInfo,
};

impl BlogService {
    /// P-01 / P-02 / P-06：解析上传的 Markdown 文件，返回确认页所需数据。
    pub async fn preview_markdown_upload(
        &self,
        filename: &str,
        raw: &str,
    ) -> AppResult<ParsedMarkdownPreview> {
        let stem = filename
            .rsplit_once('.')
            .map(|(s, _)| s)
            .unwrap_or(filename)
            .to_string();
        let parsed = parse(raw, &stem)?;
        let title = parsed.resolved_title();
        let repo = self.repo();

        let category = match parsed.category.as_deref() {
            Some(name) => repo.find_category_by_name(name).await?,
            None => None,
        };

        let mut tags = Vec::new();
        let mut tag_ids = Vec::new();
        for name in &parsed.tags {
            let found = repo.find_tags_by_name(name).await?;
            if let Some(t) = found.first() {
                tag_ids.push(t.id);
                tags.push(t.name.clone());
            } else {
                tags.push(name.clone());
            }
        }

        let cover_node_id = parsed
            .cover
            .as_deref()
            .and_then(drive_url::parse_drive_url)
            .map(|r| r.node_id);

        let slug = match parsed.slug.as_deref() {
            Some(s) => Some(blog_slug::validate_manual(s)?),
            None => blog_slug::auto_generate(&title),
        };

        let conflict = match &slug {
            Some(s) => repo
                .find_article_by_slug(s)
                .await?
                .map(|a| SlugConflictInfo {
                    article_id: a.id,
                    title: a.title,
                    slug: a.slug,
                }),
            None => None,
        };

        Ok(ParsedMarkdownPreview {
            filename: filename.to_string(),
            title,
            slug,
            published_at: parsed.date.as_deref().and_then(parse_date),
            category: parsed.category.clone(),
            category_id: category.as_ref().map(|c| c.id),
            category_name: parsed.category.clone(),
            tags,
            tag_ids,
            tag_names: parsed.tags.clone(),
            visibility: parsed.resolved_visibility(),
            summary: parsed.resolved_summary(),
            cover: parsed.cover.clone(),
            cover_node_id,
            content_md: parsed.body.clone(),
            original_md: raw.to_string(),
            conflict,
        })
    }

    /// P-03 / P-04 / P-05 / P-07：确认后入库。
    pub async fn publish_markdown_upload(
        &self,
        params: PublishMarkdownParams,
    ) -> AppResult<PublishMarkdownResult> {
        let title = params.title.trim().to_string();
        if title.is_empty() {
            return Err(AppError::business_with(
                ErrorCode::ValidationFailed,
                "标题不能为空",
            ));
        }

        let repo = self.repo();
        let mut warnings = Vec::new();

        // 解析并校验手填 slug；没填时从标题生成。
        let manual_slug = match params.slug.as_deref().map(str::trim) {
            Some(s) if !s.is_empty() => Some(blog_slug::validate_manual(s)?),
            _ => None,
        };
        let base_slug = match &manual_slug {
            Some(s) => s.clone(),
            None => blog_slug::auto_generate(&title).ok_or_else(|| {
                AppError::business_with(
                    ErrorCode::ValidationFailed,
                    "无法从标题生成别名，请手动指定一个",
                )
            })?,
        };

        let existing = repo.find_article_by_slug(&base_slug).await?;
        if existing.is_some() {
            match params.conflict_strategy {
                ConflictStrategy::Error => {
                    return Err(crate::services::blog::slug_conflict("文章", &base_slug));
                }
                ConflictStrategy::CreateNew => {
                    // 自动生成新 slug，两篇并存。
                }
                ConflictStrategy::Overwrite => {}
            }
        }

        let category_id = super::taxonomy::resolve_category(
            &repo,
            params.category_id,
            params.category_name.as_deref(),
            params.taxonomy_missing,
            &mut warnings,
        )
        .await?;
        let tag_ids = super::taxonomy::resolve_tags(
            &repo,
            &params.tag_names,
            params.taxonomy_missing,
            &mut warnings,
        )
        .await?;

        let published_at = match params.visibility {
            Visibility::Public => Some(params.published_at.unwrap_or_else(chrono::Utc::now)),
            _ => params.published_at,
        };

        let article_id = if let (Some(found), ConflictStrategy::Overwrite) =
            (&existing, params.conflict_strategy)
        {
            let update = crate::repositories::sqlx::UpdateArticle {
                title,
                slug: found.slug.clone(),
                summary: params.summary.clone(),
                content_md: params.content_md.clone(),
                cover_node_id: params.cover_node_id,
                cover_url: params.cover_url.clone(),
                category_id,
                visibility: params.visibility,
                is_top: found.is_top,
                published_at,
            };
            let current_revision = repo.current_revision(found.id).await?.unwrap_or(1);
            match repo
                .update_article(found.id, current_revision, &update)
                .await?
            {
                Ok(_) => {}
                Err(conflict) => {
                    return Err(crate::services::blog::content_modified(
                        conflict.expected,
                        conflict.current,
                    ));
                }
            }
            common::sync_article_tags(self.pool(), found.id, &tag_ids).await?;
            found.id
        } else {
            let slug = match existing {
                Some(_) => blog_slug::find_available_auto_slug(&repo, &base_slug).await?,
                None => base_slug.clone(),
            };
            let new = NewArticle {
                title,
                slug: slug.clone(),
                summary: params.summary.clone(),
                content_md: params.content_md.clone(),
                cover_node_id: params.cover_node_id,
                cover_url: params.cover_url.clone(),
                category_id,
                visibility: params.visibility,
                is_top: false,
                source: ArticleSource::Upload,
                published_at,
            };
            let id = repo.insert_article(&new).await?;
            if !tag_ids.is_empty() {
                common::sync_article_tags(self.pool(), id, &tag_ids).await?;
            }
            id
        };

        // 原文保留：只在入库成功后写，避免半截状态。
        repo.set_original_md(article_id, Some(&params.original_md))
            .await?;

        self.media_ref()
            .sync_article(
                article_id,
                &params.content_md,
                params.cover_node_id,
                params.cover_url.as_deref(),
            )
            .await?;

        let slug = repo
            .find_article(article_id)
            .await?
            .map(|a| a.slug)
            .unwrap_or(base_slug);

        Ok(PublishMarkdownResult {
            article_id,
            slug,
            overwritten: existing.is_some()
                && params.conflict_strategy == ConflictStrategy::Overwrite,
            warnings,
        })
    }
}
