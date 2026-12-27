//! 后台文章的内部辅助。
//!
//! 拆出来单独放 —— 标签校验与同名警告被创建、更新、批量三处共用，
//! 放在主文件里会让它超过行数上限。

use crate::error::{AppError, AppResult, ErrorCode};
use crate::models::blog::{AdminArticleSort, TagId, TagMatchMode};

use super::BlogService;

impl BlogService {
    // ---- 内部辅助 ----

    /// 校验标签 ID 都存在。
    pub(crate) async fn validate_tag_ids(&self, ids: &[TagId]) -> AppResult<Vec<TagId>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }

        let repo = self.repo();
        let existing = repo.existing_tag_ids(ids).await?;

        // 去重并保持传入顺序。
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if seen.insert(*id) {
                out.push(*id);
            }
        }

        for id in &out {
            if !existing.contains(id) {
                return Err(AppError::business_with(
                    ErrorCode::TagNotFound,
                    format!("标签 {id} 不存在"),
                ));
            }
        }

        Ok(out)
    }

    /// 同名标签警告。**警告不阻断操作**（需求 J-27）。
    pub(crate) async fn tag_name_warnings(&self, tag_ids: &[TagId]) -> Vec<String> {
        let repo = self.repo();
        let mut warnings = Vec::new();

        for id in tag_ids {
            let Ok(Some(tag)) = repo.find_tag(*id).await else {
                continue;
            };
            let same_name = repo.find_tags_by_name(&tag.name).await.unwrap_or_default();
            if same_name.len() > 1 {
                warnings.push(super::tag_name_warning(&tag.name));
            }
        }

        warnings
    }

    /// 后台排序的默认值。
    pub fn default_admin_sort() -> AdminArticleSort {
        AdminArticleSort::UpdatedAt
    }

    /// 标签匹配模式的默认值。
    pub fn default_tag_mode() -> TagMatchMode {
        TagMatchMode::And
    }
}
