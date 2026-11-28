-- 回滚网盘节点表。
--
-- 注意：DROP TABLE 会连带删除所有网盘元数据。
-- 文件内容在磁盘上**不受影响**（磁盘文件不归数据库管），
-- 回滚后磁盘上的文件仍在，需要手工清理 storage/drive/。
--
-- ON DELETE CASCADE 的自引用：SQLite 会自动处理自引用外键，
-- 不需要先删行。根节点行也没了，重新 up 时会重新插入。
DROP TABLE IF EXISTS drive_node;
