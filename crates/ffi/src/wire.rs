//! The wire format of a time (see the crate docs) and the zone argument.

use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime};
use localagenda_core::{When, Zone};

use crate::AgendaError;

const DATE: &str = "%Y-%m-%d";
const DATETIME: &str = "%Y-%m-%dT%H:%M:%S";

pub(crate) fn to_wire(w: &When) -> String {
    match w {
        When::Date(d) => d.format(DATE).to_string(),
        When::Floating(l) => l.format(DATETIME).to_string(),
        When::Zoned { local, tzid } => format!("{}[{tzid}]", local.format(DATETIME)),
        When::Utc(l) => format!("{}Z", l.format(DATETIME)),
    }
}

fn naive(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s, DATETIME).or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M")).ok()
}

pub(crate) fn from_wire(s: &str) -> Result<When, AgendaError> {
    let s = s.trim();
    let bad = || AgendaError::invalid(format!("`{s}` is not a time (expected 2026-12-01, 2026-12-01T09:00:00, ...[Zone] or ...Z)"));
    if let Some(rest) = s.strip_suffix(']') {
        let (local, tzid) = rest.split_once('[').ok_or_else(bad)?;
        let local = naive(local).ok_or_else(bad)?;
        if tzid.is_empty() {
            return Err(bad());
        }
        return Ok(When::Zoned { local, tzid: tzid.to_string() });
    }
    if let Ok(d) = NaiveDate::parse_from_str(s, DATE) {
        return Ok(When::Date(d));
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Ok(When::Utc(dt.naive_utc()));
    }
    naive(s).map(When::Floating).ok_or_else(bad)
}

pub(crate) fn opt_from_wire(s: Option<&str>) -> Result<Option<When>, AgendaError> {
    s.map(from_wire).transpose()
}

pub(crate) fn zone(name: &str) -> Result<Zone, AgendaError> {
    Zone::named(name).ok_or_else(|| AgendaError::invalid(format!("`{name}` is not a known time zone")))
}

/// `HH:MM` or `HH:MM:SS`.
pub(crate) fn clock(s: &str) -> Result<NaiveTime, AgendaError> {
    NaiveTime::parse_from_str(s.trim(), "%H:%M:%S")
        .or_else(|_| NaiveTime::parse_from_str(s.trim(), "%H:%M"))
        .map_err(|_| AgendaError::invalid(format!("`{s}` is not a time of day (HH:MM)")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_round_trips() {
        for s in ["2026-12-01", "2026-12-01T09:00:00", "2026-12-01T09:00:00[America/Sao_Paulo]", "2026-12-01T09:00:00Z"] {
            let w = from_wire(s).expect("parses");
            assert_eq!(to_wire(&w), s);
        }
    }

    #[test]
    fn offsets_and_fractions_become_utc() {
        assert_eq!(to_wire(&from_wire("2026-12-01T12:00:00-03:00").expect("parses")), "2026-12-01T15:00:00Z");
        assert_eq!(to_wire(&from_wire("2026-12-01T09:00:00.250Z").expect("parses")), "2026-12-01T09:00:00Z");
        assert_eq!(to_wire(&from_wire("2026-12-01T09:00").expect("parses")), "2026-12-01T09:00:00");
    }

    #[test]
    fn garbage_is_an_error() {
        for s in ["", "tomorrow", "2026-13-01", "2026-12-01T09:00:00[]", "2026-12-01T09:00:00[", "x[UTC]"] {
            assert!(matches!(from_wire(s), Err(AgendaError::Invalid { .. })), "{s}");
        }
        assert!(zone("Mars/Base").is_err());
        assert!(clock("25:00").is_err());
        assert_eq!(clock("08:30").expect("parses"), NaiveTime::from_hms_opt(8, 30, 0).expect("valid"));
    }
}
