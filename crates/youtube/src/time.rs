//! وقت UTC بصيغة RFC 3339 بلا أي مكتبة تواريخ.
//!
//! يوتيوب يقبل `publishAt` بصيغة RFC 3339 UTC. العرض والتحليل هنا مقصوران على
//! `YYYY-MM-DDTHH:MM:SSZ`، ويُتحقَّق من التاريخ بإعادة توليده ومقارنته.

use crate::Error;
use std::time::{SystemTime, UNIX_EPOCH};

/// الوقت الحالي بالثواني.
pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or_default()
}

/// أقل مهلة مستقبلية مقبولة للجدولة (دقيقة).
pub const MIN_SCHEDULE_LEAD: i64 = 60;

/// تحويل الثواني إلى `YYYY-MM-DDTHH:MM:SSZ`.
pub fn to_rfc3339(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// تحليل `YYYY-MM-DDTHH:MM:SSZ` إلى ثواني unix (يرفض ما لا يطابق الصيغة).
pub fn parse_rfc3339(value: &str) -> Option<i64> {
    let bytes = value.as_bytes();
    if bytes.len() != 20 || bytes[4] != b'-' || bytes[7] != b'-' || bytes[10] != b'T' {
        return None;
    }
    if bytes[13] != b':' || bytes[16] != b':' || bytes[19] != b'Z' {
        return None;
    }
    let digits = |start: usize, len: usize| -> Option<i64> {
        let slice = value.get(start..start + len)?;
        if !slice.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        slice.parse::<i64>().ok()
    };

    let year = digits(0, 4)?;
    let month = digits(5, 2)?;
    let day = digits(8, 2)?;
    let hour = digits(11, 2)?;
    let minute = digits(14, 2)?;
    let second = digits(17, 2)?;

    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }

    let secs = days_from_civil(year, month as u32, day as u32) * 86_400
        + hour * 3_600
        + minute * 60
        + second;

    // إعادة التوليد تكشف الأيام غير الموجودة (31 فبراير مثلاً).
    if to_rfc3339(secs) == value {
        Some(secs)
    } else {
        None
    }
}

/// التحقق من وقت جدولة: صيغة صحيحة، وفي المستقبل بفارق كافٍ.
pub fn validate_schedule(value: &str, now: i64) -> Result<i64, Error> {
    let secs = parse_rfc3339(value.trim()).ok_or_else(|| {
        Error::InvalidInput("صيغة وقت النشر يجب أن تكون YYYY-MM-DDTHH:MM:SSZ".to_string())
    })?;
    if secs < now + MIN_SCHEDULE_LEAD {
        return Err(Error::InvalidInput(
            "وقت النشر يجب أن يكون في المستقبل".to_string(),
        ));
    }
    Ok(secs)
}

/// التاريخ الميلادي من عدد الأيام منذ 1970 (خوارزمية Hinnant).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = (z - era * 146_097) as u64;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era as i64 + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let month = month as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// عدد الأيام منذ 1970 لتاريخ ميلادي.
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = (year - era * 400) as u64;
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let mp = u64::from(mp);
    let day_of_year = (153 * mp + 2) / 5 + day as u64 - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era as i64 - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_and_known_dates() {
        assert_eq!(to_rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(to_rfc3339(1_700_000_000), "2023-11-14T22:13:20Z");
        assert_eq!(to_rfc3339(1_767_225_600), "2026-01-01T00:00:00Z");
    }

    #[test]
    fn parses_what_it_formats() {
        for secs in [
            0,
            1,
            951_782_400,
            1_700_000_000,
            1_767_225_600,
            4_102_444_800,
        ] {
            let text = to_rfc3339(secs);
            assert_eq!(parse_rfc3339(&text), Some(secs), "{text}");
        }
    }

    #[test]
    fn rejects_wrong_shapes_and_impossible_dates() {
        for bad in [
            "",
            "2026-01-01",
            "2026-01-01T00:00:00",
            "2026-01-01 00:00:00Z",
            "2026-13-01T00:00:00Z",
            "2026-02-30T00:00:00Z",
            "2026-01-01T24:00:00Z",
            "x026-01-01T00:00:00Z",
            "2026-01-01T00:00:00+02:00",
        ] {
            assert_eq!(parse_rfc3339(bad), None, "{bad}");
        }
    }

    #[test]
    fn leap_day_is_valid_in_2028_only() {
        assert!(parse_rfc3339("2028-02-29T12:00:00Z").is_some());
        assert!(parse_rfc3339("2026-02-29T12:00:00Z").is_none());
    }

    #[test]
    fn schedule_must_be_in_the_future() {
        let now = 1_767_225_600;
        assert!(validate_schedule("2026-01-02T00:00:00Z", now).is_ok());
        assert!(validate_schedule("2026-01-01T00:00:30Z", now).is_err());
        assert!(validate_schedule("2025-12-31T23:59:00Z", now).is_err());
        assert!(validate_schedule("bad", now).is_err());
    }
}
