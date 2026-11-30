-- 回滚 FTS5 全文索引。
--
-- 虚拟表与触发器是启动时建的（见 up.sql 注释），但回滚时能删干净就删。
-- DROP 对不存在的对象不报错，所以没有 FTS5 的机器上执行也是安全的。
DROP TRIGGER IF EXISTS trg_article_fts_ai;
DROP TRIGGER IF EXISTS trg_article_fts_au;
DROP TRIGGER IF EXISTS trg_article_fts_ad;
DROP TABLE IF EXISTS article_fts;
