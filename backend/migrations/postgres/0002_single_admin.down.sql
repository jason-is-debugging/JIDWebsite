DROP INDEX IF EXISTS uq_admin_account_singleton;

ALTER TABLE admin_account DROP COLUMN IF EXISTS singleton;
