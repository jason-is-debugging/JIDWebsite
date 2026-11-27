//! 时间戳存取。
//!
//! **只用 SQLite**（契约 §六 B-01）。SQLite 没有原生时间类型，
//! 所以时间统一以 **RFC 3339 字符串**（UTC）存进 TEXT 列 ——
//! ISO 8601 的字典序就是时间序，排序可以直接交给 SQL。
//!
//! 读出来再解析成 `DateTime<Utc>`，业务层拿到的仍是强类型。

use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};

use crate::error::{AppError, AppResult};

/// 时间列的存储格式：RFC 3339，UTC，秒级精度，带 `Z`。
///
/// 秒级精度与契约 §1.5 一致；亚秒精度没有使用场景，反而让索引变大。
pub fn format_timestamp(value: DateTime<Utc>) -> String {
    value.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// 解析时间列。
///
/// 兼容几种常见写法：RFC 3339 带 `Z`、带偏移、带空格分隔。
/// 解析不了时返回内部错误，不静默吞掉。
pub fn parse_timestamp(raw: &str) -> AppResult<DateTime<Utc>> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        return Ok(dt.with_timezone(&Utc));
    }

    if let Ok(naive) = NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M:%S") {
        return Ok(Utc.from_utc_datetime(&naive));
    }

    if let Ok(naive) = NaiveDateTime::parse_from_str(raw, "%Y-%m-%d %H:%M:%S") {
        return Ok(Utc.from_utc_datetime(&naive));
    }

    Err(AppError::Internal(format!("时间戳解析失败：{raw}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn formats_as_rfc3339_utc() {
        let dt = Utc.with_ymd_and_hms(2026, 11, 27, 4, 40, 0).unwrap();
        assert_eq!(format_timestamp(dt), "2026-11-27T04:40:00Z");
    }

    #[test]
    fn round_trips() {
        let dt = Utc.with_ymd_and_hms(2026, 11, 27, 4, 40, 0).unwrap();
        let parsed = parse_timestamp(&format_timestamp(dt)).unwrap();
        assert_eq!(parsed, dt);
    }

    #[test]
    fn parses_offset_formats() {
        let parsed = parse_timestamp("2026-11-27T04:40:00+00:00").unwrap();
        assert_eq!(
            parsed,
            Utc.with_ymd_and_hms(2026, 11, 27, 4, 40, 0).unwrap()
        );
    }

    #[test]
    fn parses_space_separated_formats() {
        let parsed = parse_timestamp("2026-11-27 04:40:00").unwrap();
        assert_eq!(
            parsed,
            Utc.with_ymd_and_hms(2026, 11, 27, 4, 40, 0).unwrap()
        );
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_timestamp("not-a-date").is_err());
        assert!(parse_timestamp("").is_err());
    }
}
