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

#[cfg(test)]
mod tests {
    use super::*;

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
