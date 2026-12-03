//! Helpers for changing events: times and the optional text fields.

use chrono::Duration;
use localagenda_core::recur::expand;
use localagenda_core::{Event, Reminder, When, Zone};
use serde_json::Value;

use crate::Args;
use crate::args::{str_arg, when_arg};

/// A field that may be set, cleared (`null` or `""`) or left alone (absent).
pub fn opt_text(a: &Args, key: &str) -> Result<Option<Option<String>>, String> {
    if !a.contains_key(key) {
        return Ok(None);
    }
    Ok(Some(str_arg(a, key)?.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)))
}

pub fn reminders(a: &Args) -> Result<Option<Vec<Reminder>>, String> {
    let Some(v) = a.get("reminders_minutes").filter(|v| !v.is_null()) else { return Ok(None) };
    let list = v.as_array().ok_or("`reminders_minutes` must be a list of whole numbers (minutes before the start)")?;
    list.iter()
        .map(|m| {
            let n = m.as_i64().and_then(|n| i32::try_from(n).ok()).filter(|n| (-525_600..=525_600).contains(n));
            n.map(|minutes_before| Reminder { minutes_before }).ok_or_else(|| format!("`reminders_minutes`: {m} is not a sensible number of minutes"))
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

/// An all-day end given as the last day (inclusive) becomes the exclusive end the file keeps.
fn exclusive_end(end: When) -> When {
    match end {
        When::Date(_) => end.plus(Duration::days(1)),
        other => other,
    }
}

/// Apply `start`/`end` from the arguments to `e`. A new start without an end keeps the length.
pub fn apply_times(e: &mut Event, a: &Args, zone: Zone) -> Result<(), String> {
    let new_start = when_arg(a, "start", zone)?;
    let new_end = when_arg(a, "end", zone)?;
    let all_day = a.get("all_day").and_then(Value::as_bool);
    let old = e.clone();
    let start_given = new_start.is_some();
    if let Some(mut s) = new_start {
        if all_day == Some(true) && !s.is_date() {
            s = When::Date(s.in_zone(zone).date());
        }
        e.start = s;
    } else if all_day.is_some_and(|d| d != e.start.is_date()) {
        return Err("`all_day` can only change together with a new `start`".into());
    }
    match new_end {
        Some(end) => e.end = Some(exclusive_end(end)),
        None if start_given || all_day.is_some() => e.end = keep_length(&old, &e.start, zone),
        None => {}
    }
    if e.start.is_date() != e.end.as_ref().map_or(e.start.is_date(), When::is_date) {
        return Err("`start` and `end` must both be dates (all-day) or both be times".into());
    }
    if e.end.as_ref().is_some_and(|end| end.instant(zone) < e.start.instant(zone)) {
        return Err("`end` is before `start`".into());
    }
    Ok(())
}

/// The end for `start` that keeps `old`'s length (days for all-day events, else the exact span).
fn keep_length(old: &Event, start: &When, zone: Zone) -> Option<When> {
    let end = old.end.as_ref()?;
    match (&old.start, start) {
        (When::Date(a), When::Date(_)) => end.is_date().then(|| {
            start.plus(match end {
                When::Date(b) => *b - *a,
                _ => Duration::days(1),
            })
        }),
        (a, b) if !a.is_date() && !b.is_date() => Some(start.plus(end.instant(zone) - a.instant(zone))),
        _ => None,
    }
}

/// Refuse a recurrence the `rrule` crate cannot read (so a bad rule never reaches the file).
pub fn check_recurrence(e: &Event, zone: Zone) -> Result<(), String> {
    if e.recurrence.is_none() {
        return Ok(());
    }
    let from = e.start.instant(zone);
    match expand(e, from, from + Duration::days(1), zone).warning {
        Some(w) => Err(w),
        None => Ok(()),
    }
}
