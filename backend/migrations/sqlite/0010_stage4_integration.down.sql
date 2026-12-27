-- 回滚阶段四新增结构。
PRAGMA foreign_keys = OFF;

DROP INDEX IF EXISTS idx_media_ref_target;
DROP INDEX IF EXISTS idx_media_ref_node;
DROP TABLE IF EXISTS media_ref;

DROP INDEX IF EXISTS idx_drive_node_download_count;
ALTER TABLE drive_node DROP COLUMN download_count;

ALTER TABLE article DROP COLUMN original_md;

PRAGMA foreign_keys = ON;
