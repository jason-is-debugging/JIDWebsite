-- 阶段四：媒体引用、下载计数与本地 MD 原文。
--
-- 设计要点：
--   - media_ref 记录「哪个网盘节点被哪篇文章 / 哪个站点配置引用」。
--     不用 FK ON DELETE CASCADE 绑 article：删除文章后要能主动清理脏引用，
--     而 R-07 的巡检依赖「引用还在、文章已不在」这种脏数据能被检测出来。
--     绑 drive_node 的 FK 用 ON DELETE CASCADE —— 节点删除后引用自然消失，
--     避免删除后还留着指向不存在节点的记录。
--   - ref_type 用 CHECK 约束限定 post / settings，与规格一致。
--   - download_count 挂在 drive_node 上，0 起算，节点删除时随行消失。
--   - article.original_md 保存推送时的原始文件文本（含 front matter），
--     供「重新同步」使用，普通在线编辑不受影响。
CREATE TABLE IF NOT EXISTS media_ref (
    id         INTEGER      PRIMARY KEY AUTOINCREMENT,
    node_id    INTEGER      NOT NULL,
    ref_type   VARCHAR(16)  NOT NULL,
    ref_id     INTEGER      NOT NULL,
    created_at VARCHAR(32)  NOT NULL,

    CONSTRAINT ck_media_ref_type
        CHECK (ref_type IN ('post', 'settings')),
    CONSTRAINT uq_media_ref_target
        UNIQUE (node_id, ref_type, ref_id),
    CONSTRAINT fk_media_ref_node
        FOREIGN KEY (node_id) REFERENCES drive_node (id) ON DELETE CASCADE
);

-- 删除保护 / 详情引用数：按节点查引用
CREATE INDEX IF NOT EXISTS idx_media_ref_node
    ON media_ref (node_id);

-- R-07 脏引用清理与按文章/配置反查
CREATE INDEX IF NOT EXISTS idx_media_ref_target
    ON media_ref (ref_type, ref_id);

-- N-13 下载计数。默认 0，节点删除时随行消失。
ALTER TABLE drive_node ADD COLUMN download_count INTEGER NOT NULL DEFAULT 0;
CREATE INDEX IF NOT EXISTS idx_drive_node_download_count
    ON drive_node (download_count DESC);

-- P-07 原文保留。NULL = 在线编辑创建的文章。
ALTER TABLE article ADD COLUMN original_md TEXT NULL;
