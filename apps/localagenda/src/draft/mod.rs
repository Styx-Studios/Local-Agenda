//! What the editors work on: the text a person types, turned back into an event or a task. Pure
//! (no UI), so the rules are unit tests: what is refused, what is kept from the original.

mod event;
mod task;

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use localagenda_core::{When, Zone};

pub use event::EventForm;
pub use task::TaskForm;

/// Why a form was refused (the dialog says it in the user's language).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormError {
    EmptyTitle,
    BadStart,
    BadEnd,
    EndBeforeStart,
    BadDue,
}

/// The simple repeats the editor offers. A rule the editor does not know is kept as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Repeat {
    Never,
    Daily,
    Weekly,
    Monthly,
    Yearly,
    Custom(String),
}

impl Repeat {
    pub const SIMPLE: [Repeat; 5] = [Repeat::Never, Repeat::Daily, Repeat::Weekly, Repeat::Monthly, Repeat::Yearly];

    pub fn rule(&self) -> Option<String> {
        match self {
            Repeat::Never => None,
            Repeat::Daily => Some("FREQ=DAILY".into()),
            Repeat::Weekly => Some("FREQ=WEEKLY".into()),
            Repeat::Monthly => Some("FREQ=MONTHLY".into()),
            Repeat::Yearly => Some("FREQ=YEARLY".into()),
            Repeat::Custom(rule) => Some(rule.clone()),
        }
    }

    pub fn from_rule(rule: Option<&str>) -> Repeat {
        match rule.map(|r| r.trim().trim_start_matches("RRULE:").to_ascii_uppercase()).as_deref() {
            None | Some("") => Repeat::Never,
            Some("FREQ=DAILY") => Repeat::Daily,
            Some("FREQ=WEEKLY") => Repeat::Weekly,
            Some("FREQ=MONTHLY") => Repeat::Monthly,
            Some("FREQ=YEARLY") => Repeat::Yearly,
            Some(_) => Repeat::Custom(rule.unwrap_or_default().trim().to_string()),
        }
    }
}

pub fn parse_date(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d").ok()
}

pub fn parse_time(text: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(text.trim(), "%H:%M").ok()
}

/// A date and a time typed in two fields, as a wall clock.
pub fn parse_datetime(date: &str, time: &str) -> Option<NaiveDateTime> {
    Some(parse_date(date)?.and_time(parse_time(time)?))
}

/// The value to write for a wall-clock time `wanted`: the original value when it already means
/// that moment (so an untouched time is not rewritten in another form), else a new one in `zone`.
pub fn when_for(original: Option<&When>, wanted: NaiveDateTime, zone: Zone) -> When {
    match original {
        Some(w) if !w.is_date() && w.in_zone(zone) == wanted => w.clone(),
        _ => When::parse_input(&wanted.format("%Y-%m-%dT%H:%M:%S").to_string(), zone).unwrap_or(When::Floating(wanted)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_repeats_round_trip_and_others_are_kept() {
        for r in Repeat::SIMPLE {
            assert_eq!(Repeat::from_rule(r.rule().as_deref()), r);
        }
        let custom = Repeat::from_rule(Some("FREQ=WEEKLY;BYDAY=MO,WE"));
        assert_eq!(custom.rule().as_deref(), Some("FREQ=WEEKLY;BYDAY=MO,WE"));
        assert_eq!(Repeat::from_rule(Some("RRULE:freq=daily")), Repeat::Daily);
    }

    #[test]
    fn typed_dates_and_times_are_strict() {
        assert!(parse_datetime("2026-12-02", "09:30").is_some());
        for (d, t) in [("2026-13-02", "09:30"), ("2026-12-02", "25:00"), ("02/12/2026", "09:30"), ("", "")] {
            assert!(parse_datetime(d, t).is_none(), "{d} {t}");
        }
    }
}
