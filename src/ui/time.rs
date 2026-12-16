use jiff::{civil::DateTime, tz::TimeZone};

pub(super) fn label(zone: &TimeZone) -> &str {
    if zone.is_unknown() {
        "UTC (fuseau inconnu)"
    } else {
        zone.iana_name().unwrap_or("Heure locale")
    }
}

pub(super) fn local(stamp: &str, zone: &TimeZone) -> Option<DateTime> {
    Some(zone.to_datetime(stamp.parse().ok()?))
}

const MONTHS: [&str; 12] = [
    "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.",
    "déc.",
];
pub(super) fn activity(stamp: &str, zone: &TimeZone) -> (String, String) {
    let Some(at) = local(stamp, zone) else {
        return ("Date inconnue".into(), String::new());
    };
    let month = MONTHS[at.month() as usize - 1];
    (
        format!("{} {month} {:04}", at.day(), at.year()),
        at.strftime("%H:%M").to_string(),
    )
}

pub(super) fn short_activity(stamp: &str, zone: &TimeZone) -> String {
    let Some(at) = local(stamp, zone) else {
        return "Session sans titre".into();
    };
    format!(
        "Session du {} {} à {} h {:02}",
        at.day(),
        MONTHS[at.month() as usize - 1],
        at.hour(),
        at.minute()
    )
}

fn zoned(at: i128, zone: &TimeZone) -> Option<jiff::ZonedDateTime> {
    Some(
        jiff::Timestamp::from_nanosecond(at)
            .ok()?
            .to_zoned_datetime(zone.clone()),
    )
}

pub(super) fn clock(at: i128, zone: &TimeZone) -> String {
    zoned(at, zone).map_or_else(
        || "Heure inconnue".into(),
        |at| at.strftime("%H:%M").to_string(),
    )
}

pub(super) fn day(at: i128, zone: &TimeZone) -> String {
    zoned(at, zone).map_or_else(
        || "Date inconnue".into(),
        |at| {
            format!(
                "{} {} {:04}",
                at.day(),
                MONTHS[at.month() as usize - 1],
                at.year()
            )
        },
    )
}

pub(super) fn session_date(start: Option<i128>, now: i128, zone: &TimeZone) -> String {
    let Some(start) = start else {
        return "Date inconnue".into();
    };
    let date = day(start, zone);
    let minutes = (now - start).abs() / 60_000_000_000;
    let age = match minutes {
        0 => return format!("{date} · à l’instant"),
        1..60 => format!("{minutes} min"),
        60..1440 => format!("{} h", minutes / 60),
        1440..2880 => "1 jour".into(),
        _ => format!("{} jours", minutes / 1440),
    };
    let direction = if start > now { "dans" } else { "il y a" };
    format!("{date} · {direction} {age}")
}

pub(super) fn precise(at: i128, zone: &TimeZone) -> String {
    zoned(at, zone).map_or_else(
        || "Date inconnue".into(),
        |at| at.strftime("%F %T%.f %:z").to_string(),
    )
}

pub(super) fn stamp(event: &crate::imports::activity::Event, zone: &TimeZone) -> String {
    event.at.map_or_else(
        || format!("Sans date · n° {}", event.position),
        |at| precise(at, zone),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_age_uses_elapsed_time_and_the_local_start_date() {
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let start = "2026-03-28T23:30:00Z"
            .parse::<jiff::Timestamp>()
            .unwrap()
            .as_nanosecond();
        for (minutes, age) in [
            (0, "à l’instant"),
            (59, "il y a 59 min"),
            (120, "il y a 2 h"),
            (1440, "il y a 1 jour"),
            (2880, "il y a 2 jours"),
            (-60, "dans 1 h"),
        ] {
            assert_eq!(
                session_date(Some(start), start + minutes * 60_000_000_000, &zone),
                format!("29 mars 2026 · {age}")
            );
        }
        assert_eq!(session_date(None, start, &zone), "Date inconnue");
    }

    #[test]
    fn timeline_dates_preserve_local_day_offset_and_fraction() {
        let paris = TimeZone::get("Europe/Paris").unwrap();
        let instant: jiff::Timestamp = "2026-10-25T00:30:00.123456789Z".parse().unwrap();
        let at = instant.as_nanosecond();
        assert_eq!(clock(at, &paris), "02:30");
        assert_eq!(day(at, &paris), "25 oct. 2026");
        assert_eq!(precise(at, &paris), "2026-10-25 02:30:00.123456789 +02:00");
        let later: jiff::Timestamp = "2026-10-25T01:30:00Z".parse().unwrap();
        assert_eq!(clock(later.as_nanosecond(), &paris), "02:30");
        assert!(precise(later.as_nanosecond(), &paris).ends_with("+01:00"));
        let toronto = TimeZone::get("America/Toronto").unwrap();
        let new_year: jiff::Timestamp = "2026-01-01T04:30:00Z".parse().unwrap();
        assert_eq!(day(new_year.as_nanosecond(), &toronto), "31 déc. 2025");
        assert_eq!(clock(at, &TimeZone::unknown()), "00:30");
    }

    #[test]
    fn a_missing_system_zone_is_distinct_from_a_user_in_utc() {
        let unknown = TimeZone::unknown();
        assert_eq!(label(&unknown), "UTC (fuseau inconnu)");
        assert_eq!(label(&TimeZone::UTC), "UTC");
        assert_eq!(activity("2026-07-01T10:15:00Z", &unknown).1, "10:15");
    }

    #[test]
    fn activity_uses_the_local_calendar_date() {
        let zone = TimeZone::get("America/Toronto").unwrap();
        assert_eq!(
            activity("2026-01-01T04:30:00.000000000Z", &zone),
            ("31 déc. 2025".into(), "23:30".into())
        );
        assert_eq!(activity("", &zone), ("Date inconnue".into(), String::new()));
        assert!(local("2026-02-30T12:00:00Z", &zone).is_none());
    }

    #[test]
    fn events_use_the_offset_at_the_instant_of_the_clock_change() {
        let paris = TimeZone::get("Europe/Paris").unwrap();
        for (stamp, expected) in [
            ("2026-03-29T00:59:59Z", "01:59:59"),
            ("2026-03-29T01:00:00Z", "03:00:00"),
            ("2026-10-25T01:00:00Z", "02:00:00"),
        ] {
            let at = local(stamp, &paris).unwrap();
            assert_eq!(at.strftime("%T").to_string(), expected);
        }
    }
}
