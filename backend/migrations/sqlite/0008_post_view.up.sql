-- 阅读量去重状态。
--
-- 契约：agent_outputs/backend-lead/阶段三-博客数据模型.md §2.5
--
-- ⚠️ 与 article.view_count 是两回事：
--    view_count = 累计计数（只增不减，会被清零）
--    post_view  = 去重依据（有时间窗、会被清理）
--
-- visitor_hash 是 cookie 值与 IP 哈希的组合再哈希 —— 合成一个哈希后
-- "任一因子不同即算新访问"直接就是"哈希不同"，主键约束直接兜住。
CREATE TABLE IF NOT EXISTS post_view (
    post_id      INTEGER NOT NULL,
    visitor_hash VARCHAR(64) NOT NULL,
    viewed_at    VARCHAR(32) NOT NULL,

    CONSTRAINT pk_post_view
        PRIMARY KEY (post_id, visitor_hash),
    CONSTRAINT fk_post_view_post
        FOREIGN KEY (post_id) REFERENCES article (id) ON DELETE CASCADE
);

-- 清理过期记录：WHERE viewed_at < ?
CREATE INDEX IF NOT EXISTS idx_post_view_viewed_at
    ON post_view (viewed_at);
