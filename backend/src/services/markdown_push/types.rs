//! 本地 Markdown 推送的数据结构。

use crate::models::blog::Visibility;

/// 解析出来的 front matter 与正文。
#[derive(Debug, Clone)]
pub struct ParsedFrontMatter {
    pub title: Option<String>,
    pub slug: Option<String>,
    pub date: Option<String>,
    pub category: Option<String>,
    pub tags: Vec<String>,
    pub visibility: Option<Visibility>,
    pub summary: Option<String>,
    pub cover: Option<String>,
    pub body: String,
    /// 文件名（去扩展名），作为标题兜底。
    pub fallback_title: String,
}

impl ParsedFrontMatter {
    /// 最终标题：front matter → 首个一级标题 → 文件名。
    pub fn resolved_title(&self) -> String {
        if let Some(t) = self
            .title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return t.to_string();
        }
        if let Some(h1) = self
            .body
            .lines()
            .map(str::trim)
            .find(|l| l.starts_with("# ") && !l.starts_with("## "))
            .map(|l| l.trim_start_matches('#').trim())
            .filter(|s| !s.is_empty())
        {
            return h1.to_string();
        }
        self.fallback_title.clone()
    }

    /// 最终摘要：front matter → 正文前 150 字。
    pub fn resolved_summary(&self) -> String {
        match self
            .summary
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(s) => s.to_string(),
            None => crate::models::blog::summary::auto_extract(&self.body),
        }
    }

    /// 最终可见性：**默认草稿**（规格 §2.4）。
    pub fn resolved_visibility(&self) -> Visibility {
        self.visibility.unwrap_or(Visibility::Draft)
    }
}

/// 上传解析确认页返回的数据。
#[derive(Debug, Clone)]
pub struct ParsedMarkdownPreview {
    pub filename: String,
    pub title: String,
    pub slug: Option<String>,
    pub published_at: Option<chrono::DateTime<chrono::Utc>>,
    pub category: Option<String>,
    pub category_id: Option<i64>,
    pub category_name: Option<String>,
    pub tags: Vec<String>,
    pub tag_ids: Vec<i64>,
    pub tag_names: Vec<String>,
    pub visibility: Visibility,
    pub summary: String,
    pub cover: Option<String>,
    pub cover_node_id: Option<i64>,
    pub content_md: String,
    pub original_md: String,
    /// 同 slug 冲突的文章（若有）。
    pub conflict: Option<SlugConflictInfo>,
}

/// 同 slug 冲突信息。
#[derive(Debug, Clone, serde::Serialize)]
pub struct SlugConflictInfo {
    pub article_id: i64,
    pub title: String,
    pub slug: String,
}

/// 冲突处理策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictStrategy {
    /// 覆盖原文章，保留 ID。
    Overwrite,
    /// 存为新文章，自动生成新 slug。
    CreateNew,
    /// 报错，不入库。
    Error,
}

impl ConflictStrategy {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "overwrite" => Some(Self::Overwrite),
            "create_new" => Some(Self::CreateNew),
            "error" => Some(Self::Error),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Overwrite => "overwrite",
            Self::CreateNew => "create_new",
            Self::Error => "error",
        }
    }
}

/// 分类 / 标签匹配不到时的策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaxonomyMissingStrategy {
    /// 匹配不到就新建。
    Create,
    /// 匹配不到就跳过。
    Skip,
}

impl TaxonomyMissingStrategy {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "create" => Some(Self::Create),
            "skip" => Some(Self::Skip),
            _ => None,
        }
    }
}

/// 入库请求体（确认页提交）。
#[derive(Debug, Clone)]
pub struct PublishMarkdownParams {
    pub filename: String,
    pub title: String,
    pub slug: Option<String>,
    pub published_at: Option<chrono::DateTime<chrono::Utc>>,
    pub category_id: Option<i64>,
    /// 解析出的分类名称（确认页可改成已有分类 ID）。
    pub category_name: Option<String>,
    pub tag_ids: Vec<i64>,
    /// 解析出的标签名称（确认页可改成已有标签 ID）。
    pub tag_names: Vec<String>,
    pub visibility: Visibility,
    pub summary: String,
    pub cover_node_id: Option<i64>,
    pub cover_url: Option<String>,
    pub content_md: String,
    pub original_md: String,
    pub conflict_strategy: ConflictStrategy,
    pub taxonomy_missing: TaxonomyMissingStrategy,
}

/// 入库结果。
#[derive(Debug, Clone)]
pub struct PublishMarkdownResult {
    pub article_id: i64,
    pub slug: String,
    pub overwritten: bool,
    pub warnings: Vec<String>,
}
