-- 收紧字段长度口径，与契约 §1.9 裁决保持一致。
--
-- 背景：契约 v1.1 裁决以界面设计为准，把 `slogan` 收紧到 60、
-- `seo_description` 收紧到 160。应用层校验已改成 60 / 160，
-- 但建表 DDL 里的列宽还是旧的 200 / 300 ——
-- PostgreSQL 会按列宽截断/报错，SQLite 不校验列宽，两边行为不一致。
--
-- 同时补上 §2.3 要求的两个预留列 `logo_node_id` / `avatar_node_id`：
-- 阶段一恒为 null（不设默认值即为 null），阶段二改网盘后填节点 ID。
-- 阶段一接口不暴露这两个字段。

-- PostgreSQL
ALTER TABLE site_config ALTER COLUMN slogan TYPE VARCHAR(60);
ALTER TABLE site_config ALTER COLUMN seo_description TYPE VARCHAR(160);

ALTER TABLE site_config ADD COLUMN IF NOT EXISTS logo_node_id BIGINT NULL;
ALTER TABLE site_config ADD COLUMN IF NOT EXISTS avatar_node_id BIGINT NULL;
