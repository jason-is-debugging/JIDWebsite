//! 媒体引用业务。
//!
//! 规格 §2.2 / R-01 ~ R-08：
//!
//! - 文章保存时扫描正文 / 封面中的网盘地址，建立或更新 `media_ref`；
//! - 站点配置的 Logo / 头像也计入引用；
//! - 删除网盘节点前做引用检查（默认拒绝，返回引用数与文章标题，`force=true` 可强制）；
//! - R-07 清理指向已删文章 / 已删配置项的脏引用。
//!
//! 所有权限与规则判断集中在本层，仓储层只负责读写。

use sqlx::SqlitePool;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::repositories::sqlx::{MediaRefWithTitle, SqlxMediaRefRepository};
use crate::services::drive_url;

/// 引用来源类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaRefType {
    /// 文章（含正文媒体与封面）。
    Post,
    /// 站点配置（Logo / 头像）。
    Settings,
}

impl MediaRefType {
    pub fn as_str(self) -> &'static str {
        match self {
            MediaRefType::Post => "post",
            MediaRefType::Settings => "settings",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "post" => Some(MediaRefType::Post),
            "settings" => Some(MediaRefType::Settings),
            _ => None,
        }
    }
}

/// 一条引用记录（巡检用）。
#[derive(Debug, Clone)]
pub struct MediaRef {
    pub node_id: i64,
    pub ref_type: MediaRefType,
    pub ref_id: i64,
}

/// 删除保护的错误数据。
#[derive(Debug, Clone)]
pub struct RefBlockingDelete {
    /// 涉及引用总数。
    pub count: usize,
    /// 关联的文章 / 配置标题（去重）。
    pub titles: Vec<String>,
}

/// 提取文章正文、封面与外部封面地址里引用的网盘节点 ID。
///
/// 外部封面地址若形如本站网盘地址也会被识别 —— 保证"改了封面也同步改引用"。
pub fn extract_article_node_ids(
    content_md: &str,
    cover_node_id: Option<i64>,
    cover_url: Option<&str>,
) -> Vec<i64> {
    let mut ids: Vec<i64> = drive_url::scan_drive_urls(content_md)
        .into_iter()
        .map(|r| r.node_id)
        .collect();

    if let Some(id) = cover_node_id {
        if id > 0 {
            ids.push(id);
        }
    }
    if let Some(url) = cover_url {
        if let Some(parsed) = drive_url::parse_drive_url(url) {
            ids.push(parsed.node_id);
        }
    }

    dedup_ids(ids)
}

/// 提取站点配置里 Logo / 头像引用的网盘节点 ID。
pub fn extract_settings_node_ids(
    logo_node_id: Option<i64>,
    avatar_node_id: Option<i64>,
    logo_url: Option<&str>,
    avatar_url: Option<&str>,
) -> Vec<i64> {
    let mut ids = Vec::new();

    for id in [logo_node_id, avatar_node_id].into_iter().flatten() {
        if id > 0 {
            ids.push(id);
        }
    }
    for url in [logo_url, avatar_url].into_iter().flatten() {
        if let Some(parsed) = drive_url::parse_drive_url(url) {
            ids.push(parsed.node_id);
        }
    }

    dedup_ids(ids)
}

/// 去重并保持首次出现顺序。
fn dedup_ids(ids: Vec<i64>) -> Vec<i64> {
    let mut seen = std::collections::HashSet::new();
    ids.into_iter().filter(|id| seen.insert(*id)).collect()
}

/// 媒体引用服务。
#[derive(Clone)]
pub struct MediaRefService {
    repo: SqlxMediaRefRepository,
}

impl MediaRefService {
    pub fn new(pool: SqlitePool) -> Self {
        Self {
            repo: SqlxMediaRefRepository::new(pool),
        }
    }

    /// 同步一篇文章的全部引用（写库前需确认文章已存在）。
    pub async fn sync_article(
        &self,
        article_id: i64,
        content_md: &str,
        cover_node_id: Option<i64>,
        cover_url: Option<&str>,
    ) -> AppResult<()> {
        let ids = extract_article_node_ids(content_md, cover_node_id, cover_url);
        self.repo
            .replace_refs(&ids, MediaRefType::Post, article_id)
            .await
    }

    /// 同步站点配置的全部引用（按 `site_config` 行粒度：草稿与已发布版本各记一份）。
    pub async fn sync_settings(
        &self,
        config_id: i64,
        logo_node_id: Option<i64>,
        avatar_node_id: Option<i64>,
        logo_url: Option<&str>,
        avatar_url: Option<&str>,
    ) -> AppResult<()> {
        let ids = extract_settings_node_ids(logo_node_id, avatar_node_id, logo_url, avatar_url);
        self.repo
            .replace_refs(&ids, MediaRefType::Settings, config_id)
            .await
    }

    /// 删除文章时清理其引用。
    pub async fn remove_article(&self, article_id: i64) -> AppResult<()> {
        self.repo.delete_refs(MediaRefType::Post, article_id).await
    }

    /// 清理某个配置项（草稿 / 已发布行）的引用。
    pub async fn remove_settings(&self, config_id: i64) -> AppResult<()> {
        self.repo
            .delete_refs(MediaRefType::Settings, config_id)
            .await
    }

    /// 统计单个节点的引用数（R-06）。
    pub async fn count_for_node(&self, node_id: i64) -> AppResult<i64> {
        self.repo.count_for_node(node_id).await
    }

    /// 批量统计节点引用数（后台列表一次性查完，避免 N+1）。
    pub async fn counts_for_nodes(
        &self,
        node_ids: &[i64],
    ) -> AppResult<std::collections::HashMap<i64, i64>> {
        self.repo.counts_for_nodes(node_ids).await
    }

    /// 删除保护检查（R-05）。
    ///
    /// 返回 `Some(blocking)` 表示**应当拒绝删除**，前端可展示引用数与文章标题。
    /// 目录删除要检查整棵子树的引用 —— 删目录同样会裂图。
    pub async fn check_delete(
        &self,
        node_id: i64,
        is_dir: bool,
        force: bool,
    ) -> AppResult<Option<RefBlockingDelete>> {
        if force {
            return Ok(None);
        }

        let node_ids = if is_dir {
            self.repo.subtree_node_ids(node_id).await?
        } else {
            vec![node_id]
        };

        let refs = self.repo.list_refs_for_nodes(&node_ids).await?;
        if refs.is_empty() {
            return Ok(None);
        }

        let mut seen = std::collections::HashSet::new();
        let mut titles = Vec::new();
        for r in &refs {
            let label = if r.title.trim().is_empty() {
                format!("{} #{}", r.ref_type.as_str(), r.ref_id)
            } else {
                r.title.clone()
            };
            if seen.insert(label.clone()) {
                titles.push(label);
            }
        }

        Ok(Some(RefBlockingDelete {
            count: refs.len(),
            titles,
        }))
    }

    /// R-07 脏引用清理：删掉指向已不存在文章 / 已不存在配置项的引用。
    pub async fn cleanup_dirty(&self) -> AppResult<i64> {
        let all = self.repo.list_all().await?;
        let post_ids: Vec<i64> = all
            .iter()
            .filter(|r| r.ref_type == MediaRefType::Post)
            .map(|r| r.ref_id)
            .collect();
        let settings_ids: Vec<i64> = all
            .iter()
            .filter(|r| r.ref_type == MediaRefType::Settings)
            .map(|r| r.ref_id)
            .collect();

        let existing_posts = self.repo.existing_article_ids(&post_ids).await?;
        let existing_settings = self.repo.existing_config_ids(&settings_ids).await?;

        let deleted_posts = self
            .repo
            .delete_dirty_refs(MediaRefType::Post, &existing_posts)
            .await?;
        let deleted_settings = self
            .repo
            .delete_dirty_refs(MediaRefType::Settings, &existing_settings)
            .await?;

        Ok(deleted_posts + deleted_settings)
    }

    /// 删除保护被触发时的统一业务错误（明确错误码 `50008`）。
    pub fn delete_blocked_error(blocking: &RefBlockingDelete) -> AppError {
        let titles = blocking.titles.join("、");
        AppError::business_with(
            ErrorCode::MediaRefExists,
            format!(
                "该文件被 {} 处引用（{}），请先处理引用或使用强制删除",
                blocking.count, titles
            ),
        )
    }

    /// 取某节点的引用明细（后台接口用）。
    pub async fn list_refs_for_node(&self, node_id: i64) -> AppResult<Vec<MediaRefWithTitle>> {
        self.repo.list_refs_for_node(node_id).await
    }

    /// 取一组节点的引用明细，并附上文章 / 配置标题。
    pub async fn list_refs_for_nodes(&self, node_ids: &[i64]) -> AppResult<Vec<MediaRefWithTitle>> {
        self.repo.list_refs_for_nodes(node_ids).await
    }

    /// 取子树内全部节点 ID（目录删除保护与引用查询共用）。
    pub async fn subtree_node_ids(&self, root_id: i64) -> AppResult<Vec<i64>> {
        self.repo.subtree_node_ids(root_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_article_node_ids_dedups_body_and_cover() {
        let md = "![a](/api/drive/file/3/content) [b](/api/drive/files/4/download) ![c](/api/drive/file/3/content)";
        let ids = extract_article_node_ids(md, Some(4), Some("/api/drive/file/3/content"));
        assert_eq!(ids, vec![3, 4]);
    }

    #[test]
    fn extract_settings_node_ids_includes_url_form() {
        let ids = extract_settings_node_ids(
            Some(2),
            None,
            Some("/api/drive/files/9/content"),
            Some("https://cdn.example.com/a.png"),
        );
        assert_eq!(ids, vec![2, 9]);
    }

    #[test]
    fn media_ref_type_round_trips() {
        for t in [MediaRefType::Post, MediaRefType::Settings] {
            assert_eq!(MediaRefType::parse(t.as_str()), Some(t));
        }
        assert_eq!(MediaRefType::parse("other"), None);
    }
}
