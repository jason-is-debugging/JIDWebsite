//! 运维命令行工具的共享逻辑。
//!
//! 只有 `reset-admin` 这个 bin 用得到，但逻辑放在 lib 里才能写单测 ——
//! bin 里的代码没法被集成测试引用。
//!
//! 拆成三个部分：
//! - [`args`] —— 参数解析与校验，纯逻辑，不碰数据库
//! - [`db_ops`] —— 数据库写操作，全部在事务里

pub mod args;
pub mod db_ops;
pub mod inspect;

#[cfg(test)]
mod args_tests;
