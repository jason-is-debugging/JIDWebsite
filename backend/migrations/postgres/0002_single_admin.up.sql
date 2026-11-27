-- 保证全站最多只有一个管理员账号。
--
-- 背景：`uq_admin_account_username` 只保证"用户名不重复"，
-- 并发初始化时 10 个不同用户名的请求会全部插入成功 —— 这与
-- "管理员只有一个，且只能建一次"的规则冲突。
--
-- 做法：加一个常量列 `singleton`，固定为 1，并在它上面建唯一索引。
-- 唯一索引作用在常量列上，等价于"这张表最多一行"。
-- 并发下第二个插入必然撞唯一约束，由仓储层映射成"已初始化"拒绝。

ALTER TABLE admin_account ADD COLUMN singleton SMALLINT NOT NULL DEFAULT 1;

CREATE UNIQUE INDEX uq_admin_account_singleton ON admin_account (singleton);
