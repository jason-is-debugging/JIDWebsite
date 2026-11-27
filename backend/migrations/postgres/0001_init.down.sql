-- 阶段一初始表结构的回滚（PostgreSQL）。
--
-- 回滚顺序与建表相反：先删外键指向的表。

DROP INDEX IF EXISTS idx_login_attempt_ip_created;
DROP INDEX IF EXISTS idx_login_attempt_username_created;
DROP TABLE IF EXISTS login_attempt;

DROP INDEX IF EXISTS idx_site_config_status;
DROP TABLE IF EXISTS site_config;

DROP INDEX IF EXISTS idx_admin_session_expires_at;
DROP INDEX IF EXISTS idx_admin_session_admin_id;
DROP TABLE IF EXISTS admin_session;

DROP TABLE IF EXISTS admin_account;
