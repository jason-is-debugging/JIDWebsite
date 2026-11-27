-- 补上契约 §2.3 要求的两个预留列 `logo_node_id` / `avatar_node_id`。
--
-- 阶段一恒为 null（不设默认值即为 null），阶段二改网盘后填节点 ID。
-- 阶段一接口不暴露这两个字段。
--
-- **注意**：契约 §1.9 收紧的 `slogan ≤ 60` / `seo_description ≤ 160`
-- 不在这里改 —— SQLite 不校验 VARCHAR 列宽，
-- 长度由应用层校验兜底（`config_service::validate_content`）。
-- PostgreSQL 版才需要改列类型。

ALTER TABLE site_config ADD COLUMN logo_node_id INTEGER NULL;
ALTER TABLE site_config ADD COLUMN avatar_node_id INTEGER NULL;
