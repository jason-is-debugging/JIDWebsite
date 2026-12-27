//! HTTP 处理函数。
//!
//! 这一层只做参数解析、调 service、组装响应。
//! **权限校验不在这里**，全在 service 层。

pub mod auth;
pub mod blog;
pub mod drive;
pub mod drive_admin;
pub mod health;
pub mod home;
pub mod media_ref;
pub mod setup;
pub mod site_assets;
pub mod site_config;
