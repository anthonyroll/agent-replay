use serde_json::Value;

pub(super) fn iso_utc(value: &str) -> Option<String> {
    let (seconds, nanos) = parse_instant(value)?;
    from_unix(seconds, nanos)
}

pub(super) fn parse_instant(value: &str) -> Option<(i64, u32)> {
    let bytes = value.as_bytes();
    if bytes.len() < 20
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || !matches!(bytes.get(10).copied(), Some(b'T' | b't'))
        || bytes.get(13) != Some(&b':')
        || bytes.get(16) != Some(&b':')
    {
        return None;
    }
    let year = number(&bytes[0..4])? as i64;
    let month = number(&bytes[5..7])? as i64;
    let day = number(&bytes[8..10])? as i64;
    let hour = number(&bytes[11..13])? as i64;
    let minute = number(&bytes[14..16])? as i64;
    let second = number(&bytes[17..19])? as i64;
    if year == 0
        || !(1..=12).contains(&month)
        || !(0..=23).contains(&hour)
        || !(0..=59).contains(&minute)
        || !(0..=59).contains(&second)
    {
        return None;
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let month_days = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if !(1..=month_days[(month - 1) as usize]).contains(&day) {
        return None;
    }

    let mut index = 19;
    let mut nanos = 0u32;
    if bytes.get(index) == Some(&b'.') {
        index += 1;
        let fraction_start = index;
        while bytes.get(index).is_some_and(u8::is_ascii_digit) {
            index += 1;
        }
        if fraction_start == index {
            return None;
        }
        let digits = &bytes[fraction_start..index];
        for digit in digits.iter().take(9) {
            nanos = nanos * 10 + u32::from(*digit - b'0');
        }
        for _ in digits.len().min(9)..9 {
            nanos *= 10;
        }
    }
    let zone = bytes.get(index..)?;
    let offset = if zone.len() == 1 && matches!(zone[0], b'Z' | b'z') {
        0i64
    } else if zone.len() == 6 && matches!(zone[0], b'+' | b'-') && zone[3] == b':' {
        let hours = number(&zone[1..3])? as i64;
        let minutes = number(&zone[4..6])? as i64;
        if hours > 23 || minutes > 59 {
            return None;
        }
        let value = hours * 3600 + minutes * 60;
        if zone[0] == b'+' { value } else { -value }
    } else {
        return None;
    };
    let seconds = days_from_civil(year, month, day)
        .checked_mul(86_400)?
        .checked_add(hour * 3_600 + minute * 60 + second)?
        .checked_sub(offset)?;
    Some((seconds, nanos))
}

pub(super) fn elapsed_ms(start: &str, end: &str) -> Option<u64> {
    let (s, ns) = parse_instant(start)?;
    let (e, ne) = parse_instant(end)?;
    let nanos = i128::from(e - s) * 1_000_000_000 + i128::from(ne) - i128::from(ns);
    u64::try_from(nanos.div_euclid(1_000_000)).ok()
}

pub(super) fn unix_time(value: &Value) -> Option<String> {
    if let Some(value) = value.as_str() {
        return iso_utc(value);
    }
    if let Some(parts) = value.as_array() {
        let seconds = number_value(parts.first()?)?;
        let nanos = match parts.get(1) {
            Some(value) => number_value(value)?,
            None => 0,
        };
        return from_unix(i64::try_from(seconds).ok()?, u32::try_from(nanos).ok()?);
    }
    None
}

pub(super) fn unix_nanos(value: &Value) -> Option<String> {
    let value = value.as_u64().or_else(|| value.as_str()?.parse().ok())?;
    let seconds = i64::try_from(value / 1_000_000_000).ok()?;
    from_unix(seconds, (value % 1_000_000_000) as u32)
}

fn number(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    bytes.iter().try_fold(0u32, |value, digit| {
        value.checked_mul(10)?.checked_add(u32::from(*digit - b'0'))
    })
}

fn number_value(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_str()?.parse().ok())
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = year - if month <= 2 { 1 } else { 0 };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let shifted_month = month + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

pub(super) fn from_unix(seconds: i64, nanos: u32) -> Option<String> {
    if nanos >= 1_000_000_000 {
        return None;
    }
    let days = seconds.div_euclid(86_400) + 719_468;
    let seconds_of_day = seconds.rem_euclid(86_400);
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += if month <= 2 { 1 } else { 0 };
    if !(1..=9999).contains(&year) {
        return None;
    }
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{nanos:09}Z",
        seconds_of_day / 3_600,
        seconds_of_day / 60 % 60,
        seconds_of_day % 60
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_offsets_and_fractional_seconds_for_ordering() {
        assert_eq!(
            iso_utc("2026-12-10T09:00:00+01:00").as_deref(),
            Some("2026-12-10T08:00:00.000000000Z")
        );
        assert_eq!(
            iso_utc("2026-12-10T08:00:00.25Z").as_deref(),
            Some("2026-12-10T08:00:00.250000000Z")
        );
        assert_eq!(
            iso_utc("2026-12-10T08:00:00Z").as_deref(),
            Some("2026-12-10T08:00:00.000000000Z")
        );
    }

    #[test]
    fn converts_otlp_epoch_forms_and_rejects_invalid_dates() {
        assert_eq!(
            unix_time(&serde_json::json!([1709208000, 100])).as_deref(),
            Some("2024-02-29T12:00:00.000000100Z")
        );
        assert_eq!(
            unix_nanos(&serde_json::json!("1709208000100000000")).as_deref(),
            Some("2024-02-29T12:00:00.100000000Z")
        );
        assert_eq!(iso_utc("2025-02-29T12:00:00Z"), None);
        assert_eq!(iso_utc("2024-02-29T12:00:00"), None);
    }

    #[test]
    fn computes_elapsed_milliseconds() {
        assert_eq!(
            elapsed_ms(
                "2026-12-10T23:59:59.500000000Z",
                "2026-12-11T00:00:00.750000000Z"
            ),
            Some(1_250)
        );
        assert_eq!(
            elapsed_ms(
                "2026-12-10T08:00:00.123456789Z",
                "2026-12-10T08:00:00.987654321Z"
            ),
            Some(864)
        );
        assert_eq!(
            elapsed_ms(
                "2026-12-10T08:00:00.123456789Z",
                "2026-12-10T08:00:00.123456789Z"
            ),
            Some(0)
        );
        assert_eq!(elapsed_ms("bad", "2026-12-10T08:00:00.000000000Z"), None);
        assert_eq!(
            elapsed_ms(
                "2026-12-10T08:00:00.000000000Z",
                "2026-12-10T07:59:59.999999999Z"
            ),
            None
        );
    }
}
