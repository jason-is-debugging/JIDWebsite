DROP INDEX IF EXISTS uq_admin_account_singleton;

-- SQLite 3.35+ 支持 DROP COLUMN；旧版本会报错，属可接受。
ALTER TABLE admin_account DROP COLUMN singleton;
