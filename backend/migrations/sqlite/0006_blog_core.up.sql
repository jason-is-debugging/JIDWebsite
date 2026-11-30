-- 博客文章 / 分类 / 标签。
--
-- 契约：agent_outputs/backend-lead/阶段三-博客数据模型.md §2.1 ~ §2.3
--
-- 存储分离基线：文章正文进数据库，封面/图片内容在网盘磁盘上。
-- 两套权限独立基线：visibility 与网盘 permission 毫无关系。
--
-- 三张表放同一个迁移：article.category_id → category 有 FK 依赖，
-- 必须一起建、一起回滚（数据模型 §1.2）。
CREATE TABLE IF NOT EXISTS article (
    id            INTEGER      PRIMARY KEY AUTOINCREMENT,
    title         VARCHAR(255) NOT NULL,
    slug          VARCHAR(64)  NOT NULL,
    summary       VARCHAR(500) NULL,
    content_md    TEXT         NOT NULL DEFAULT '',
    cover_node_id INTEGER      NULL,
    cover_url     VARCHAR(1024) NULL,
    category_id   INTEGER      NULL,
    visibility    VARCHAR(16)  NOT NULL DEFAULT 'draft',
    is_top        INTEGER      NOT NULL DEFAULT 0,
    view_count    INTEGER      NOT NULL DEFAULT 0,
    published_at  VARCHAR(32)  NULL,
    source        VARCHAR(16)  NOT NULL DEFAULT 'editor',
    revision      INTEGER      NOT NULL DEFAULT 1,
    created_at    VARCHAR(32)  NOT NULL,
    updated_at    VARCHAR(32)  NOT NULL,

    CONSTRAINT ck_article_visibility
        CHECK (visibility IN ('public', 'private', 'draft')),
    CONSTRAINT ck_article_is_top
        CHECK (is_top IN (0, 1)),
    CONSTRAINT ck_article_view_count
        CHECK (view_count >= 0),
    CONSTRAINT ck_article_revision
        CHECK (revision >= 1),
    CONSTRAINT ck_article_source
        CHECK (source IN ('editor', 'upload')),
    CONSTRAINT uq_article_slug
        UNIQUE (slug),
    CONSTRAINT fk_article_cover_node
        FOREIGN KEY (cover_node_id) REFERENCES drive_node (id) ON DELETE SET NULL,
    CONSTRAINT fk_article_category
        FOREIGN KEY (category_id) REFERENCES category (id) ON DELETE SET NULL
);

-- ① 访客列表的主查询：WHERE visibility = 'public' ORDER BY is_top DESC, published_at DESC, id DESC
CREATE INDEX IF NOT EXISTS idx_article_visibility_published
    ON article (visibility, is_top, published_at DESC, id DESC);

-- ② 后台列表的默认排序：ORDER BY updated_at DESC, id DESC
CREATE INDEX IF NOT EXISTS idx_article_updated_at
    ON article (updated_at DESC, id DESC);

-- ③ 按发布时间排序（后台 published_at 排序 / 上一篇下一篇）
CREATE INDEX IF NOT EXISTS idx_article_published_at
    ON article (published_at DESC, id DESC);

-- ④ 按阅读量排序（hot 排序）
CREATE INDEX IF NOT EXISTS idx_article_view_count
    ON article (view_count DESC, published_at DESC, id DESC);

-- ⑤ 按分类筛选：WHERE category_id = ?
CREATE INDEX IF NOT EXISTS idx_article_category_id
    ON article (category_id);

-- ⑥ 按可见性分组计数（后台 counts 角标）
CREATE INDEX IF NOT EXISTS idx_article_visibility
    ON article (visibility);

-- 博客分类。
--
-- ⚠️ name 的 UNIQUE 是大小写敏感的（SQLite BINARY 排序规则）。
--    分类名唯一是需求 J-29 的硬要求 —— 同名分类会让筛选体验混乱。
CREATE TABLE IF NOT EXISTS category (
    id            INTEGER      PRIMARY KEY AUTOINCREMENT,
    name          VARCHAR(64)  NOT NULL,
    slug          VARCHAR(64)  NOT NULL,
    description   VARCHAR(500) NULL,
    sort_order    INTEGER      NOT NULL DEFAULT 0,
    cover_node_id INTEGER      NULL,
    created_at    VARCHAR(32)  NOT NULL,
    updated_at    VARCHAR(32)  NOT NULL,

    CONSTRAINT uq_category_name
        UNIQUE (name),
    CONSTRAINT uq_category_slug
        UNIQUE (slug),
    CONSTRAINT ck_category_sort_order
        CHECK (sort_order >= 0),
    CONSTRAINT fk_category_cover_node
        FOREIGN KEY (cover_node_id) REFERENCES drive_node (id) ON DELETE SET NULL
);

-- 访客 / 后台分类列表排序：ORDER BY sort_order ASC, name ASC
CREATE INDEX IF NOT EXISTS idx_category_sort_order
    ON category (sort_order ASC, name ASC);

-- 博客标签。
--
-- ⚠️ name 故意不设 UNIQUE：允许"标签云里两个同名标签"，
--    新建时给警告而不是报错（需求 J-27 / 冲突记录 C-04）。
CREATE TABLE IF NOT EXISTS tag (
    id         INTEGER     PRIMARY KEY AUTOINCREMENT,
    name       VARCHAR(64) NOT NULL,
    slug       VARCHAR(64) NOT NULL,
    color      VARCHAR(32) NOT NULL DEFAULT 'default',
    created_at VARCHAR(32) NOT NULL,
    updated_at VARCHAR(32) NOT NULL,

    CONSTRAINT uq_tag_slug
        UNIQUE (slug),
    CONSTRAINT ck_tag_color
        CHECK (color IN ('default', 'primary', 'success', 'warning', 'danger', 'info'))
);

-- 标签云排序（按名称排序时同数用 id 兜底）
CREATE INDEX IF NOT EXISTS idx_tag_name
    ON tag (name ASC, id ASC);
