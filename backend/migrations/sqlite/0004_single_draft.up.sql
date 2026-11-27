-- 保证站点配置里**最多只有一行草稿**。
--
-- 背景：`site_config` 的草稿是"固定最多一行"的设计（契约 §2.1），
-- `get_draft` 只会读到 `status='draft'` 的那一行。
-- 但表结构上草稿行并不受约束 —— 并发首次保存时，多个请求会同时
-- 发现"没有草稿"，然后各自 INSERT 一行，结果库里出现多行草稿，
-- 除最新那行外全成了没人读的脏数据。
--
-- 做法：建一个**部分唯一索引**，只对 `status='draft'` 的行生效。
-- SQLite 支持部分索引（`WHERE` 子句），这样 published 的历史版本
-- 不受影响 —— 它们本来就要保留多行。
--
-- 并发下第二个插入必然撞这个唯一约束，仓储层把它映射成
-- "更新已存在的草稿"，而不是报错。

CREATE UNIQUE INDEX IF NOT EXISTS uq_site_config_single_draft
    ON site_config (status)
    WHERE status = 'draft';
