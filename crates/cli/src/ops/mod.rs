//! What the tools do. Each operation takes the session and a JSON object of arguments and returns
//! JSON, so the CLI subcommands and the MCP tools call exactly the same code.

mod edit;
mod write;

use chrono::{DateTime, Duration, NaiveDate, NaiveTime, Utc};
use localagenda_core::query::{events_between, free_slots, tasks};
use localagenda_core::{Item, When, Zone};
use serde_json::{Map, Value, json};

use crate::json;
use crate::session::Session;

pub use write::{cancel_event, complete_task, create_event, create_task, move_event, update_event};

pub type Args = Map<String, Value>;
pub type Out = Result<Value, String>;

/// Most events one `list_events` call returns.
const MAX_EVENTS: usize = 500;

pub fn str_arg<'a>(a: &'a Args, key: &str) -> Result<Option<&'a str>, String> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(format!("`{key}` must be a string")),
    }
}

pub fn req_str<'a>(a: &'a Args, key: &str) -> Result<&'a str, String> {
    str_arg(a, key)?.filter(|s| !s.trim().is_empty()).ok_or_else(|| format!("missing `{key}`"))
}

pub fn bool_arg(a: &Args, key: &str) -> Result<Option<bool>, String> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(format!("`{key}` must be true or false")),
    }
}

pub fn when_arg(a: &Args, key: &str, zone: Zone) -> Result<Option<When>, String> {
    match str_arg(a, key)? {
        None => Ok(None),
        Some(s) => When::parse_input(s, zone)
            .map(Some)
            .ok_or_else(|| format!("`{key}`: `{s}` is not a date (2026-12-31) or a time (2026-12-31T14:30 or with an offset)")),
    }
}

fn clock_arg(a: &Args, key: &str, default: &str) -> Result<NaiveTime, String> {
    let s = str_arg(a, key)?.unwrap_or(default);
    NaiveTime::parse_from_str(s, "%H:%M").map_err(|_| format!("`{key}`: `{s}` is not a time like 09:00"))
}

fn int_arg(a: &Args, key: &str, default: i64) -> Result<i64, String> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v.as_i64().ok_or_else(|| format!("`{key}` must be a whole number")),
    }
}

fn calendar_arg(a: &Args) -> Result<Option<&str>, String> {
    str_arg(a, "calendar")
}

pub fn list_calendars(s: &Session, _: &Args) -> Out {
    let mut out = Vec::new();
    for e in &s.entries {
        let loaded = s.load(e)?;
        let events = loaded.items.iter().filter(|i| matches!(i, Item::Event(_))).count();
        out.push(json!({
            "id": e.cal.info().id, "name": e.cal.info().name, "color": e.cal.info().color,
            "folder": e.cal.dir().display().to_string(), "writable": e.can_write(), "read_only": e.cal.info().read_only,
            "subscription": e.cal.info().subscription.as_ref().map(|s| s.url.clone()),
            "events": events, "tasks": loaded.items.len() - events,
            "conflicts": loaded.conflicts.len(), "warnings": loaded.warnings.len(),
        }));
    }
    Ok(json!({ "calendars": out, "time_zone": s.zone.name() }))
}

/// `from` as an instant; a date means its start. `to` as an exclusive instant; a date includes that day.
fn range(a: &Args, zone: Zone) -> Result<(DateTime<Utc>, DateTime<Utc>), String> {
    let from = when_arg(a, "from", zone)?.ok_or("missing `from`")?;
    let to = match when_arg(a, "to", zone)? {
        Some(When::Date(d)) => When::Date(d.succ_opt().ok_or("`to` is out of range")?).instant(zone),
        Some(w) => w.instant(zone),
        None => from.instant(zone) + Duration::days(7),
    };
    let from = from.instant(zone);
    if to <= from {
        return Err("`to` must be after `from`".into());
    }
    Ok((from, to))
}

pub fn list_events(s: &Session, a: &Args) -> Out {
    let (from, to) = range(a, s.zone)?;
    let mut rows: Vec<(DateTime<Utc>, Value)> = Vec::new();
    let (mut truncated, mut warning) = (false, None);
    for e in s.select(calendar_arg(a)?)? {
        let found = events_between(&s.load(e)?.items, from, to, s.zone);
        truncated |= found.truncated;
        warning = warning.or(found.warning);
        let name = &e.cal.info().name;
        rows.extend(found.occurrences.iter().map(|o| (o.start.instant(s.zone), json::occurrence(o, name, s.zone))));
    }
    rows.sort_by_key(|r| r.0);
    let total = rows.len();
    let events: Vec<Value> = rows.into_iter().take(MAX_EVENTS).map(|r| r.1).collect();
    Ok(json!({ "events": events, "total": total, "truncated": truncated || total > MAX_EVENTS, "warning": warning, "time_zone": s.zone.name() }))
}

pub fn find_free_slots(s: &Session, a: &Args) -> Out {
    let day = match when_arg(a, "day", s.zone)? {
        Some(When::Date(d)) => d,
        _ => return Err("`day` must be a date like 2026-12-31".into()),
    };
    let (open, close) = (clock_arg(a, "from", "08:00")?, clock_arg(a, "to", "20:00")?);
    let min = int_arg(a, "min_minutes", 30)?;
    let start = When::Date(day).instant(s.zone);
    let end = When::Date(day.succ_opt().unwrap_or(NaiveDate::MAX)).instant(s.zone);
    let mut all = Vec::new();
    for e in s.select(calendar_arg(a)?)? {
        all.extend(events_between(&s.load(e)?.items, start, end, s.zone).occurrences);
    }
    let slots = free_slots(&all, day, open, close, min, s.zone);
    let list: Vec<Value> = slots.iter().map(|x| json!({"start": x.start.display(s.zone), "end": x.end.display(s.zone)})).collect();
    Ok(json!({ "day": day.to_string(), "free": list, "busy_events": all.iter().filter(|o| !o.all_day).count(), "time_zone": s.zone.name() }))
}

pub fn list_tasks(s: &Session, a: &Args) -> Out {
    let include_done = bool_arg(a, "include_done")?.unwrap_or(false);
    let mut out = Vec::new();
    for e in s.select(calendar_arg(a)?)? {
        let name = &e.cal.info().name;
        out.extend(tasks(&s.load(e)?.items, include_done, s.zone).iter().map(|t| json::task(t, name, s.zone)));
    }
    Ok(json!({ "tasks": out }))
}

pub fn list_conflicts(s: &Session, a: &Args) -> Out {
    let mut out = Vec::new();
    for e in s.select(calendar_arg(a)?)? {
        out.extend(s.load(e)?.conflicts.iter().map(|c| json::conflict(c, &e.cal.info().name, s.zone)));
    }
    Ok(json!({ "conflicts": out }))
}
