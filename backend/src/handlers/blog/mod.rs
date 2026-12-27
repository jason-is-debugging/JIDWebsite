//! 博客接口的 HTTP 层。
//!
//! **只做三件事**：解析请求、调用 service、组装响应。
//! 权限校验在 service 层（项目硬约定）—— handler 里不该出现任何
//! "这个资源访客能不能看"的判断。
//!
//! | 模块 | 职责 |
//! | --- | --- |
//! | [`guest`] | 访客侧 6 个接口 |
//! | [`admin_article`] | 后台文章 9 个接口 |
//! | [`admin_taxonomy`] | 后台分类与标签 10 个接口 |

pub mod admin_article;
pub mod admin_taxonomy;
pub mod guest;
pub mod markdown_push;
pub mod peer_ip;
