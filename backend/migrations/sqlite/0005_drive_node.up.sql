-- 网盘节点。文件与目录同表，用 kind 区分。
--
-- 存储分离基线：文件内容在磁盘（storage/drive/），树结构与权限在库里。
-- 两套权限独立基线：permission 与博客 visibility 毫无关系。
--
-- 契约：agent_outputs/backend-lead/阶段二-云盘数据模型.md §2.1
CREATE TABLE IF NOT EXISTS drive_node (
    id          INTEGER      PRIMARY KEY AUTOINCREMENT,
    parent_id   INTEGER      NULL,
    name        VARCHAR(255) NOT NULL,
    kind        VARCHAR(8)   NOT NULL,
    path        VARCHAR(1024) NOT NULL,
    size        INTEGER      NOT NULL DEFAULT 0,
    mime        VARCHAR(128) NULL,
    permission  VARCHAR(16)  NOT NULL DEFAULT 'inherit',
    sort_order  INTEGER      NOT NULL DEFAULT 0,
    created_at  VARCHAR(32)  NOT NULL,
    updated_at  VARCHAR(32)  NOT NULL,

    CONSTRAINT ck_drive_node_kind
        CHECK (kind IN ('file', 'dir')),
    CONSTRAINT ck_drive_node_permission
        CHECK (permission IN ('public', 'private', 'inherit')),
    CONSTRAINT ck_drive_node_size
        CHECK (size >= 0),
    CONSTRAINT fk_drive_node_parent
        FOREIGN KEY (parent_id) REFERENCES drive_node (id) ON DELETE CASCADE
);

-- ① 列出某目录的直接子节点（内容列表、树懒加载）
CREATE INDEX IF NOT EXISTS idx_drive_node_parent
    ON drive_node (parent_id);

-- ② 按路径定位磁盘文件（下载、巡检）
-- path 本身 UNIQUE —— 数据库与磁盘的一一对应关系由唯一约束兜底
CREATE UNIQUE INDEX IF NOT EXISTS uq_drive_node_path
    ON drive_node (path);

-- ③ 按 (parent_id, name) 查同级重名 —— 建唯一索引，冲突由数据库拦下
CREATE UNIQUE INDEX IF NOT EXISTS uq_drive_node_parent_name
    ON drive_node (parent_id, name);

-- ④ 权限列的等值过滤（剪枝查询的 WHERE 条件）
CREATE INDEX IF NOT EXISTS idx_drive_node_permission
    ON drive_node (permission);

-- ⑤ 文件类型筛选（阶段四 N-01 搜索 / 媒体库筛选）
CREATE INDEX IF NOT EXISTS idx_drive_node_kind
    ON drive_node (kind);

-- 根节点。parent_id 为 NULL，path 为空字符串。
--
-- 用 INSERT OR IGNORE 而不是普通 INSERT：迁移可能被重复执行
-- （sqlx 的 migrator 本身有版本表，但手工执行 up.sql 时要幂等）。
-- 根节点 name 固定 '根目录'，permission 固定 'public'（见 §3.1）。
--
-- 时间戳用固定值：根节点是"系统预置"而非"用户创建"，
-- 用固定时间戳能让回滚再迁移后的根节点时间戳保持稳定，便于巡检工具识别。
--
-- 若 id=1 已被占用，INSERT OR IGNORE 会静默跳过 ——
-- 这时应用层的启动兜底逻辑会补建。
INSERT OR IGNORE INTO drive_node
    (id, parent_id, name, kind, path, size, mime, permission, sort_order, created_at, updated_at)
VALUES
    (1, NULL, '根目录', 'dir', '', 0, NULL, 'public', 0,
     '1970-01-01T00:00:00Z', '1970-01-01T00:00:00Z');
