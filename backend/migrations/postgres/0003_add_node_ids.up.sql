-- 补上契约 §2.3 要求的两个预留列 `logo_node_id` / `avatar_node_id`。
--
-- 阶段一恒为 null（不设默认值即为 null），阶段二改网盘后填节点 ID。
-- 阶段一接口不暴露这两个字段。

ALTER TABLE site_config ADD COLUMN IF NOT EXISTS logo_node_id BIGINT NULL;
ALTER TABLE site_config ADD COLUMN IF NOT EXISTS avatar_node_id BIGINT NULL;
