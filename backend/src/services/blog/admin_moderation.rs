//! 后台流转：可见性、置顶、阅读量清零。
//!
//! ⚠️ **可见性流转的 8 条规则**（需求 §2.4.1）：
//!
//! | 原状态 → 新状态 | `published_at` |
//! | --- | --- |
//! | draft → public | **写入**当前时间 |
//! | draft → private | 保持 `NULL` |
//! | draft → draft | 不变 |
//! | public → public | 不变 |
//! | public → private | **保留**原发布时间 |
//! | public → draft | **保留**原发布时间 |
//! | private → public | **写入**当前时间 |
//! | private → private | 不变 |
//!
//! "从公开退回草稿时保留发布时间"是有意为之 —— 管理员改个错字又撤回去，
//! 发布时间不该被抹掉。

use crate::error::AppResult;
use crate::models::blog::Visibility;

use super::types::*;
use super::BlogService;

impl BlogService {
    /// 流转可见性。
    pub async fn change_visibility(
        &self,
        id: i64,
        new_visibility: Visibility,
        expected_revision: Option<i64>,
    ) -> AppResult<VisibilityChangeResult> {
        let repo = self.repo();

        // 先确认存在 —— 不存在报 404。
        let existing = self.require_article(id).await?;

        let updated = repo
            .update_visibility(id, new_visibility, expected_revision)
            .await?;

        let Some((visibility, published_at, revision)) = updated else {
            // 版本不匹配 —— 报并发冲突。
            let current = repo
                .current_revision(id)
                .await?
                .unwrap_or(existing.revision);
            return Err(super::content_modified(
                expected_revision.unwrap_or(existing.revision),
                current,
            ));
        };

        // `published_at_set` 只在"这次真的写了发布时间"时为真。
        // 从公开退回草稿时保留原值 —— 那不是"这次设的"。
        let published_at_set = new_visibility.is_public()
            && existing.visibility != Visibility::Public
            && published_at.is_some();

        Ok(VisibilityChangeResult {
            success: true,
            id,
            visibility,
            published_at_set,
            published_at: published_at.and_then(|raw| crate::db::time::parse_timestamp(&raw).ok()),
            revision,
        })
    }

    /// 设置置顶。
    pub async fn set_top(&self, id: i64, is_top: bool) -> AppResult<TopChangeResult> {
        let repo = self.repo();

        // 先确认存在。
        self.require_article(id).await?;

        let revision = repo.set_top(id, is_top).await?;
        let Some(revision) = revision else {
            return Err(crate::error::AppError::business(
                crate::error::ErrorCode::ArticleNotFound,
            ));
        };

        Ok(TopChangeResult {
            success: true,
            id,
            is_top,
            revision,
        })
    }

    /// 单篇阅读量清零。
    ///
    /// ⚠️ **不改 `revision`，不改 `updated_at`** —— 阅读量是计数器不是内容。
    pub async fn reset_article_view_count(&self, id: i64) -> AppResult<SingleViewResetResult> {
        let repo = self.repo();

        // 先确认存在 —— 不存在报 404。
        self.require_article(id).await?;

        let previous = repo.view_count_of(id).await?.unwrap_or(0);
        repo.reset_view_count(id).await?;

        Ok(SingleViewResetResult {
            success: true,
            id,
            previous_count: previous,
        })
    }

    /// 全部文章阅读量清零。
    pub async fn reset_all_view_counts(&self) -> AppResult<ViewResetResult> {
        let repo = self.repo();
        let (affected, previous_total) = repo.reset_all_view_counts().await?;

        Ok(ViewResetResult {
            success: true,
            affected,
            previous_total,
        })
    }
}
