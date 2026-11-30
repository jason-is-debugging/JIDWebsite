//! 后台分类的入参与结果类型。
//!
//! 单独成文件 —— 这些类型被 handler 直接构造，
//! 和 service 的实现放一起会让两个文件都变长。

/// 分类创建的入参。
#[derive(Debug, Clone)]
pub struct CreateCategoryParams {
    pub name: String,
    /// 手填别名。`None` = 自动生成。
    pub slug: Option<String>,
    pub description: Option<String>,
    pub sort_order: i32,
    pub cover_node_id: Option<i64>,
}

/// 分类更新的入参。
#[derive(Debug, Clone)]
pub struct UpdateCategoryParams {
    pub name: String,
    /// 手填别名。`None` = 保持原样。
    pub slug: Option<String>,
    pub description: Option<String>,
    pub sort_order: i32,
    pub cover_node_id: Option<i64>,
}

/// 创建分类的结果。
#[derive(Debug, Clone)]
pub struct CreatedCategory {
    pub id: i64,
    pub slug: String,
}
