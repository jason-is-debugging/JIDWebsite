//! SQLite 错误码分类。
//!
//! 只做一件事：把 SQLite 的错误码翻译成后端能据此决策的语义。
//! 判断依据是**错误码**而不是错误文案 —— 文案可能随 SQLite 版本变，
//! 错误码不会。

/// SQLite 主错误码：`SQLITE_BUSY`。
///
/// 另一个连接持有写锁，本次写没抢到锁。通常被 `busy_timeout` 消化掉，
/// 超时后才返回这个码。
pub const SQLITE_BUSY: u32 = 5;

/// SQLite 主错误码：`SQLITE_LOCKED`。
///
/// 同一连接内部锁冲突（共享缓存、表锁）。
pub const SQLITE_LOCKED: u32 = 6;

/// 判断 SQL 错误是不是写锁冲突。
///
/// 这类错误**不是**"数据库连不上" —— 连接是好的，只是这次写没抢到锁。
/// 报成"数据库连接失败"会让运维去查连接串、网络、防火墙，方向完全错。
///
/// sqlx-sqlite 把扩展结果码以**字符串**形式暴露（`code()` 返回
/// `Option<Cow<str>>`），所以这里把字符串解析成数字再取主码。
/// 扩展码的主码在低 8 位：`SQLITE_BUSY_SNAPSHOT`(517) 的主码同样是 5。
pub fn is_lock_contention(err: &sqlx::Error) -> bool {
    match err {
        sqlx::Error::Database(db_err) => {
            let Some(code) = db_err.code() else {
                return false;
            };

            let Ok(raw) = code.trim().parse::<u32>() else {
                return false;
            };

            let primary = primary_code(raw);
            primary == SQLITE_BUSY || primary == SQLITE_LOCKED
        }
        _ => false,
    }
}

/// 取扩展结果码的主码。
///
/// SQLite 的扩展结果码在主码上加了高位标志位，主码在低 8 位。
fn primary_code(extended: u32) -> u32 {
    extended & 0xff
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_code_strips_extended_flags() {
        // SQLITE_BUSY_SNAPSHOT = 517 = 5 | (2 << 8)，主码是 5
        assert_eq!(primary_code(517), SQLITE_BUSY);
        // SQLITE_BUSY_TIMEOUT = 773 = 5 | (3 << 8)，主码是 5
        assert_eq!(primary_code(773), SQLITE_BUSY);
        // SQLITE_CONSTRAINT_UNIQUE = 2067 = 19 | (8 << 8)，主码是 19
        assert_eq!(primary_code(2067), 19);
        // 已经是主码的原样返回
        assert_eq!(primary_code(SQLITE_BUSY), SQLITE_BUSY);
        assert_eq!(primary_code(SQLITE_LOCKED), SQLITE_LOCKED);
    }

    #[test]
    fn non_database_errors_are_not_lock_contention() {
        assert!(!is_lock_contention(&sqlx::Error::RowNotFound));
        assert!(!is_lock_contention(&sqlx::Error::PoolTimedOut));
    }
}
