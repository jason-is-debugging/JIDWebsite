-- 文章与标签的多对多关联。
--
-- 契约：agent_outputs/backend-lead/阶段三-博客数据模型.md §2.4
--
-- ⚠️ 列名是 post_id 不是 article_id —— 沿用需求 §2.9 的原始命名。
--    接口层用 article_id（前台看到的），存储层跟需求文档走。
--
-- 联合主键防重复绑定；双 FK 均 ON DELETE CASCADE：
--   - post_id → article：删文章 → 关联行全消失
--   - tag_id  → tag：    删标签 → 关联行全消失 = "删标签默认只解绑"
CREATE TABLE IF NOT EXISTS article_tag (
    post_id INTEGER NOT NULL,
    tag_id  INTEGER NOT NULL,

    CONSTRAINT pk_article_tag
        PRIMARY KEY (post_id, tag_id),
    CONSTRAINT fk_article_tag_post
        FOREIGN KEY (post_id) REFERENCES article (id) ON DELETE CASCADE,
    CONSTRAINT fk_article_tag_tag
        FOREIGN KEY (tag_id) REFERENCES tag (id) ON DELETE CASCADE
);

-- 按标签查文章（标签筛选、标签云计数）
CREATE INDEX IF NOT EXISTS idx_article_tag_tag_id
    ON article_tag (tag_id, post_id);
