-- 回滚博客核心表。
--
-- ⚠️ 顺序要紧：article 有指向 category 的 FK，先删 article 再删 category。
--    article_tag 与 post_view 已在 0007 / 0008 里删掉，但 down 脚本要能独立跑通，
--    所以这里也把它们的 DROP 带上（IF EXISTS 保证幂等）。
DROP TABLE IF EXISTS article_tag;
DROP TABLE IF EXISTS post_view;
DROP TABLE IF EXISTS article;
DROP TABLE IF EXISTS category;
DROP TABLE IF EXISTS tag;
