//! Expanding an event into its occurrences inside a time range (RFC 5545 `RRULE` by the `rrule`
//! crate), always with a limit: a rule like `FREQ=SECONDLY` must not hang the app or an agent.

use chrono::{DateTime, Duration, Utc};
use rrule::RRuleSet;
use serde::{Deserialize, Serialize};

use crate::{Event, When, Zone};

/// Most occurrences one event yields in one call.
pub const MAX_OCCURRENCES: u16 = 1000;
/// How far after its first start a rule is followed. The `rrule` crate walks every occurrence from
/// `DTSTART` up to the range asked, so a query far ahead costs CPU even when the range is short.
pub const HORIZON_YEARS: i64 = 100;

/// One concrete time slot of an event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Occurrence {
    pub uid: String,
    pub file: Option<String>,
    pub title: String,
    pub all_day: bool,
    /// `When::Date` for all-day events (the end is exclusive), else `When::Utc`.
    pub start: When,
    pub end: When,
    pub recurring: bool,
    pub location: Option<String>,
    pub origin: Option<String>,
}

/// The occurrences found, and whether the limit cut the list short.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Expansion {
    pub occurrences: Vec<Occurrence>,
    pub truncated: bool,
    /// A rule that could not be read: the event then counts only at its own start.
    pub warning: Option<String>,
}

/// The occurrences of `ev` that touch `[from, to)`. Times without a zone mean `zone`.
pub fn expand(ev: &Event, from: DateTime<Utc>, to: DateTime<Utc>, zone: Zone) -> Expansion {
    let length = length_of(ev, zone);
    let mut out = Expansion::default();
    let starts: Vec<DateTime<Utc>> = match ev.recurrence.as_deref() {
        None => vec![ev.start.instant(zone)],
        Some(_) if from > ev.start.instant(zone) + Duration::days(366 * HORIZON_YEARS) => {
            out.truncated = true;
            Vec::new()
        }
        Some(rule) => match rule_starts(ev, rule, from - length - Duration::days(1), to + Duration::days(1), zone) {
            Ok((v, cut)) => {
                out.truncated = cut;
                // All-day rules run on UTC dates; each date then means its midnight in `zone`.
                if ev.start.is_date() { v.into_iter().map(|d| When::Date(d.date_naive()).instant(zone)).collect() } else { v }
            }
            Err(e) => {
                out.warning = Some(format!("recurrence `{rule}` ignored: {e}"));
                vec![ev.start.instant(zone)]
            }
        },
    };
    for s in starts {
        let e = s + length;
        if s < to && (e > from || s >= from) {
            out.occurrences.push(occurrence(ev, s, e, zone));
        }
    }
    out
}

fn occurrence(ev: &Event, s: DateTime<Utc>, e: DateTime<Utc>, zone: Zone) -> Occurrence {
    let all_day = ev.start.is_date();
    let (start, end) = if all_day {
        (When::Date(s.with_timezone(&zone.0).date_naive()), When::Date(e.with_timezone(&zone.0).date_naive()))
    } else {
        (When::Utc(s.naive_utc()), When::Utc(e.naive_utc()))
    };
    Occurrence {
        uid: ev.uid.clone(),
        file: ev.file.clone(),
        title: ev.title.clone(),
        all_day,
        start,
        end,
        recurring: ev.recurrence.is_some(),
        location: ev.location.clone(),
        origin: ev.origin.clone(),
    }
}

/// How long one occurrence lasts (an all-day event without an end lasts a day).
fn length_of(ev: &Event, zone: Zone) -> Duration {
    match &ev.end {
        Some(end) => (end.instant(zone) - ev.start.instant(zone)).max(Duration::zero()),
        None if ev.start.is_date() => Duration::days(1),
        None => Duration::zero(),
    }
}

/// Refuses rules a calendar never needs and that only cost CPU, and text that would add lines to the file.
fn check_rule(rule: &str) -> Result<(), String> {
    if rule.chars().any(char::is_control) {
        return Err("a rule is one line, without line breaks or control characters".into());
    }
    let upper = rule.to_ascii_uppercase();
    if upper.split(';').any(|part| matches!(part.trim(), "FREQ=SECONDLY" | "FREQ=MINUTELY")) {
        return Err("rules that repeat every second or minute are not supported".into());
    }
    Ok(())
}

/// The start instants the rule yields near `[from, to)`, minus `EXDATE`s.
fn rule_starts(ev: &Event, rule: &str, from: DateTime<Utc>, to: DateTime<Utc>, zone: Zone) -> Result<(Vec<DateTime<Utc>>, bool), String> {
    let rule = rule.trim_start_matches("RRULE:");
    check_rule(rule)?;
    let mut text = format!("{}\nRRULE:{}", line(&ev.start, "DTSTART", zone), rule);
    for x in &ev.exdates {
        text.push('\n');
        text.push_str(&line(x, "EXDATE", zone));
    }
    let set: RRuleSet = text.parse().map_err(|e: rrule::RRuleError| e.to_string())?;
    let utc = rrule::Tz::UTC;
    let result = set.after(from.with_timezone(&utc)).before(to.with_timezone(&utc)).all(MAX_OCCURRENCES);
    Ok((result.dates.iter().map(|d| d.with_timezone(&Utc)).collect(), result.limited))
}

/// A `DTSTART`/`EXDATE` line the rrule parser takes: dates become UTC midnights of the date, unknown time zone names become the user's zone.
fn line(w: &When, name: &str, zone: Zone) -> String {
    let fixed = match w {
        When::Date(d) => When::Utc(d.and_time(chrono::NaiveTime::MIN)),
        When::Zoned { local, tzid } if tzid.parse::<chrono_tz::Tz>().is_err() => When::Zoned { local: *local, tzid: zone.name().to_string() },
        When::Floating(l) => When::Zoned { local: *l, tzid: zone.name().to_string() },
        other => other.clone(),
    };
    let p = fixed.to_prop(name);
    let params: String = p.params.iter().map(|(k, v)| format!(";{k}={v}")).collect();
    format!("{}{}:{}", p.name, params, p.value)
}
