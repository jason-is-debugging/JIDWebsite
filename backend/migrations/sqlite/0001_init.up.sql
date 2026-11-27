-- 阶段一初始表结构（SQLite）。
--
-- SQLite 用于本地开发与测试；生产环境用外部数据库服务。
-- 与 PostgreSQL 版的差异：自增主键用 `INTEGER PRIMARY KEY AUTOINCREMENT`，
-- 时间列用 TEXT（SQLite 没有原生时间类型）。

-- 管理员账号。全站只有这一个账号，表里永远只有 0 行或 1 行。
-- **没有 initialized 开关位**：初始化状态由"这张表有没有行"推导。
CREATE TABLE IF NOT EXISTS admin_account (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    username      VARCHAR(32)  NOT NULL,
    password_hash VARCHAR(255) NOT NULL,
    created_at    VARCHAR(32)  NOT NULL,
    updated_at    VARCHAR(32)  NOT NULL,
    CONSTRAINT uq_admin_account_username UNIQUE (username)
);

-- 管理员会话。只存 token 摘要，不存明文。
CREATE TABLE IF NOT EXISTS admin_session (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    admin_id     INTEGER      NOT NULL,
    token_hash   VARCHAR(64)  NOT NULL,
    user_agent   VARCHAR(512) NULL,
    ip_address   VARCHAR(45)  NULL,
    expires_at   VARCHAR(32)  NOT NULL,
    created_at   VARCHAR(32)  NOT NULL,
    last_used_at VARCHAR(32)  NOT NULL,
    CONSTRAINT uq_admin_session_token_hash UNIQUE (token_hash),
    CONSTRAINT fk_admin_session_admin
        FOREIGN KEY (admin_id) REFERENCES admin_account (id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_admin_session_admin_id ON admin_session (admin_id);
CREATE INDEX IF NOT EXISTS idx_admin_session_expires_at ON admin_session (expires_at);

-- 站点配置。草稿 / 发布双版本：
--   draft     固定最多一行（正在编辑的那份）
--   published 可多行，保留历史；生效版本 = version 最大的 published
CREATE TABLE IF NOT EXISTS site_config (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    status           VARCHAR(16)  NOT NULL,
    version          INTEGER      NOT NULL,
    site_name        VARCHAR(64)  NOT NULL,
    logo_url         VARCHAR(512) NULL,
    avatar_url       VARCHAR(512) NULL,
    slogan           VARCHAR(60)  NULL,
    seo_description  VARCHAR(160) NULL,
    footer_copyright VARCHAR(200) NULL,
    icp_number       VARCHAR(64)  NULL,
    about_md         TEXT         NULL,
    email            VARCHAR(128) NULL,
    social_links     TEXT         NOT NULL DEFAULT '[]',
    -- SQLite 没有布尔类型，用 0/1 存；Any 驱动解不出 SqliteTypeInfo(Bool)
    home_show_blog   INTEGER      NOT NULL DEFAULT 1,
    home_show_drive  INTEGER      NOT NULL DEFAULT 1,
    home_blog_count  INTEGER      NOT NULL DEFAULT 5,
    home_drive_count INTEGER      NOT NULL DEFAULT 5,
    published_at     VARCHAR(32)  NULL,
    created_at       VARCHAR(32)  NOT NULL,
    updated_at       VARCHAR(32)  NOT NULL,
    CONSTRAINT ck_site_config_status CHECK (status IN ('draft', 'published')),
    CONSTRAINT uq_site_config_status_version UNIQUE (status, version)
);

CREATE INDEX IF NOT EXISTS idx_site_config_status ON site_config (status);

-- 登录失败记录，用于失败锁定。
CREATE TABLE IF NOT EXISTS login_attempt (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    username   VARCHAR(32) NULL,
    ip_address VARCHAR(45) NOT NULL,
    succeeded  INTEGER     NOT NULL DEFAULT 0,
    created_at VARCHAR(32) NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_login_attempt_username_created
    ON login_attempt (username, created_at);
CREATE INDEX IF NOT EXISTS idx_login_attempt_ip_created
    ON login_attempt (ip_address, created_at);
