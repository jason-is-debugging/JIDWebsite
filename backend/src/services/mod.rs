//! 业务逻辑层。
//!
//! **权限校验集中在这一层**，不散落在各个 handler 里。
//! handler 只做参数解析与响应组装。

pub mod auth;
pub mod blog;
pub mod config_service;
pub mod crypto;
pub mod drive;
pub mod drive_logo;
pub mod drive_name;
pub mod drive_storage;
pub mod drive_upload;
pub mod drive_url;
pub mod home;
pub mod image_dim;
pub mod markdown_push;
pub mod media_ref;
pub mod setup;
pub mod site_asset;
pub mod site_asset_storage;
pub mod url_check;
pub mod validation;
