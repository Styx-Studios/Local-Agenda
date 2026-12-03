//! A point in time as iCalendar writes it: a date, a floating time, a time in a named zone, or UTC.

use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Timelike, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};

use crate::Zone;
use crate::ics::Prop;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum When {
    /// An all-day value (`VALUE=DATE`).
    Date(NaiveDate),
    /// No zone (`20261201T090000`): it means the wall clock of whoever reads it.
    Floating(NaiveDateTime),
    /// Wall clock plus `TZID`.
    Zoned { local: NaiveDateTime, tzid: String },
    /// `...Z`.
    Utc(NaiveDateTime),
}

const DATE: &str = "%Y%m%d";
const DATETIME: &str = "%Y%m%dT%H%M%S";

impl When {
    /// The current moment, in UTC, to the second.
    pub fn now() -> When {
        let t = Utc::now().naive_utc();
        When::Utc(t.with_nanosecond(0).unwrap_or(t))
    }

    pub fn is_date(&self) -> bool {
        matches!(self, When::Date(_))
    }

    /// Read a `DTSTART`-like property (also one value of a list such as `EXDATE`).
    pub fn from_prop(p: &Prop) -> Option<When> {
        When::parse_value(p.value.trim(), p.param("TZID"), p.param("VALUE"))
    }

    /// All the values of a (possibly comma-separated) date-time property.
    pub fn list_from_prop(p: &Prop) -> Vec<When> {
        p.value.split(',').filter_map(|v| When::parse_value(v.trim(), p.param("TZID"), p.param("VALUE"))).collect()
    }

    fn parse_value(v: &str, tzid: Option<&str>, kind: Option<&str>) -> Option<When> {
        if kind.is_some_and(|k| k.eq_ignore_ascii_case("DATE")) || (v.len() == 8 && !v.contains('T')) {
            return NaiveDate::parse_from_str(v, DATE).ok().map(When::Date);
        }
        if let Some(utc) = v.strip_suffix(['Z', 'z']) {
            return NaiveDateTime::parse_from_str(utc, DATETIME).ok().map(When::Utc);
        }
        let local = NaiveDateTime::parse_from_str(v, DATETIME).ok()?;
        Some(match tzid {
            Some(id) if !id.is_empty() => When::Zoned { local, tzid: id.to_string() },
            _ => When::Floating(local),
        })
    }

    /// The property that writes this value back (`name` is `DTSTART`, `EXDATE`, ...).
    pub fn to_prop(&self, name: &str) -> Prop {
        match self {
            When::Date(d) => Prop::new(name, d.format(DATE).to_string()).with_param("VALUE", "DATE"),
            When::Floating(l) => Prop::new(name, l.format(DATETIME).to_string()),
            When::Zoned { local, tzid } => Prop::new(name, local.format(DATETIME).to_string()).with_param("TZID", tzid),
            When::Utc(l) => Prop::new(name, format!("{}Z", l.format(DATETIME))),
        }
    }

    /// The instant this value means for a reader in `zone`. A date is its midnight in `zone`;
    /// an unknown `TZID` is read as the reader's wall clock.
    pub fn instant(&self, zone: Zone) -> DateTime<Utc> {
        match self {
            When::Utc(l) => l.and_utc(),
            When::Date(d) => resolve(zone.0, d.and_time(NaiveTime::MIN)),
            When::Floating(l) => resolve(zone.0, *l),
            When::Zoned { local, tzid } => resolve(tzid.parse::<Tz>().unwrap_or(zone.0), *local),
        }
    }

    /// The wall clock of this value in `zone` (a date stays a date).
    pub fn in_zone(&self, zone: Zone) -> NaiveDateTime {
        match self {
            When::Date(d) => d.and_time(NaiveTime::MIN),
            other => other.instant(zone).with_timezone(&zone.0).naive_local(),
        }
    }

    /// A value for `instant`, written in `zone` (UTC for the UTC zone).
    pub fn from_instant(instant: DateTime<Utc>, zone: Zone) -> When {
        if zone == Zone::UTC {
            return When::Utc(instant.naive_utc());
        }
        When::Zoned { local: instant.with_timezone(&zone.0).naive_local(), tzid: zone.name().to_string() }
    }

    /// The same kind of value moved by `delta`.
    pub fn plus(&self, delta: Duration) -> When {
        match self {
            When::Date(d) => When::Date(d.checked_add_signed(delta).unwrap_or(*d)),
            When::Floating(l) => When::Floating(l.checked_add_signed(delta).unwrap_or(*l)),
            When::Zoned { local, tzid } => When::Zoned { local: local.checked_add_signed(delta).unwrap_or(*local), tzid: tzid.clone() },
            When::Utc(l) => When::Utc(l.checked_add_signed(delta).unwrap_or(*l)),
        }
    }

    /// Text for people and agents: `2026-12-01` or an RFC 3339 time with the offset of `zone`.
    pub fn display(&self, zone: Zone) -> String {
        match self {
            When::Date(d) => d.format("%Y-%m-%d").to_string(),
            other => other.instant(zone).with_timezone(&zone.0).to_rfc3339(),
        }
    }

    /// Read user input: `2026-12-01`, `2026-12-01T09:30[:00]` (wall clock in `zone`) or an
    /// RFC 3339 time with `Z`/offset (kept as that instant, written in `zone`).
    pub fn parse_input(s: &str, zone: Zone) -> Option<When> {
        let s = s.trim();
        if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
            return Some(When::Date(d));
        }
        if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
            return Some(When::from_instant(dt.with_timezone(&Utc), zone));
        }
        // RFC 3339 wants seconds; "2026-12-31T14:30Z" and "…T14:30-03:00" are fine too.
        if let Some((minute, offset)) = s.split_at_checked(16).filter(|(_, o)| o.starts_with(['Z', 'z', '+', '-']))
            && let Ok(dt) = DateTime::parse_from_rfc3339(&format!("{minute}:00{offset}"))
        {
            return Some(When::from_instant(dt.with_timezone(&Utc), zone));
        }
        let local = NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S").or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M")).ok()?;
        Some(if zone == Zone::UTC { When::Utc(local) } else { When::Zoned { local, tzid: zone.name().to_string() } })
    }
}

/// A wall-clock time in `tz`; in a daylight-saving gap it moves forward by the gap.
fn resolve(tz: Tz, local: NaiveDateTime) -> DateTime<Utc> {
    match tz.from_local_datetime(&local) {
        chrono::LocalResult::Single(t) => t.with_timezone(&Utc),
        chrono::LocalResult::Ambiguous(first, _) => first.with_timezone(&Utc),
        chrono::LocalResult::None => {
            let shifted = local + Duration::hours(1);
            tz.from_local_datetime(&shifted).earliest().map_or_else(|| local.and_utc(), |t| t.with_timezone(&Utc))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_with_an_offset_needs_no_seconds() {
        let at = |s: &str| When::parse_input(s, Zone::UTC).map(|w| w.instant(Zone::UTC));
        let want = at("2026-12-31T14:30:00Z");
        assert!(want.is_some());
        assert_eq!(at("2026-12-31T14:30Z"), want);
        assert_eq!(at("2026-12-31T11:30-03:00"), want);
        assert_eq!(at("2026-12-31T16:30+02:00"), want);
        assert_eq!(at("2026-12-31T14:30Zjunk"), None);
    }
}
