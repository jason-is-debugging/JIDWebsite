-- 阶段一初始表结构（PostgreSQL）。
--
-- 时间列用 TIMESTAMP（PostgreSQL 原生类型），值以 UTC 存取。

-- 管理员账号。全站只有这一个账号，表里永远只有 0 行或 1 行。
-- **没有 initialized 开关位**：初始化状态由"这张表有没有行"推导。
CREATE TABLE IF NOT EXISTS admin_account (
    id            BIGSERIAL   PRIMARY KEY,
    username      VARCHAR(32) NOT NULL,
    password_hash VARCHAR(255) NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_admin_account_username UNIQUE (username)
);

-- 管理员会话。只存 token 摘要，不存明文。
CREATE TABLE IF NOT EXISTS admin_session (
    id           BIGSERIAL    PRIMARY KEY,
    admin_id     BIGINT       NOT NULL,
    token_hash   VARCHAR(64)  NOT NULL,
    user_agent   VARCHAR(512) NULL,
    ip_address   VARCHAR(45)  NULL,
    expires_at   TIMESTAMPTZ  NOT NULL,
    created_at   TIMESTAMPTZ  NOT NULL DEFAULT NOW(),
    last_used_at TIMESTAMPTZ  NOT NULL DEFAULT NOW(),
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
    id               BIGSERIAL    PRIMARY KEY,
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
    home_show_blog   BOOLEAN      NOT NULL DEFAULT TRUE,
    home_show_drive  BOOLEAN      NOT NULL DEFAULT TRUE,
    home_blog_count  INTEGER      NOT NULL DEFAULT 5,
    home_drive_count INTEGER      NOT NULL DEFAULT 5,
    published_at     TIMESTAMPTZ  NULL,
    created_at       TIMESTAMPTZ  NOT NULL DEFAULT NOW(),
    updated_at       TIMESTAMPTZ  NOT NULL DEFAULT NOW(),
    CONSTRAINT ck_site_config_status CHECK (status IN ('draft', 'published')),
    CONSTRAINT uq_site_config_status_version UNIQUE (status, version)
);

CREATE INDEX IF NOT EXISTS idx_site_config_status ON site_config (status);

-- 登录失败记录，用于失败锁定。
CREATE TABLE IF NOT EXISTS login_attempt (
    id         BIGSERIAL   PRIMARY KEY,
    username   VARCHAR(32) NULL,
    ip_address VARCHAR(45) NOT NULL,
    succeeded  BOOLEAN     NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_login_attempt_username_created
    ON login_attempt (username, created_at);
CREATE INDEX IF NOT EXISTS idx_login_attempt_ip_created
    ON login_attempt (ip_address, created_at);
