//! The operations that only read: calendars, events in a range, free slots, tasks, conflicts.

use chrono::{DateTime, Duration, NaiveDate, Utc};
use localagenda_core::query::{events_between, free_slots, tasks};
use localagenda_core::{Item, When, Zone};
use serde_json::{Value, json};

use crate::args::{bool_arg, calendar_arg, clock_arg, int_arg, when_arg};
use crate::{Agenda, Args, Out, json, select};

/// Most events one `list_events` call returns.
const MAX_EVENTS: usize = 500;

pub fn list_calendars(s: &dyn Agenda, _: &Args) -> Out {
    let mut out = Vec::new();
    for (cal, meta) in s.calendars().into_iter().enumerate() {
        let loaded = s.load(cal)?;
        let events = loaded.items.iter().filter(|i| matches!(i, Item::Event(_))).count();
        out.push(json!({
            "id": meta.id, "name": meta.name, "color": meta.color,
            "folder": meta.folder, "writable": meta.can_write(), "read_only": meta.read_only,
            "subscription": meta.subscription,
            "events": events, "tasks": loaded.items.len() - events,
            "conflicts": loaded.conflicts.len(), "warnings": loaded.warnings.len(),
        }));
    }
    Ok(json!({ "calendars": out, "time_zone": s.zone().name() }))
}

fn name_of(s: &dyn Agenda, cal: usize) -> String {
    s.calendars().get(cal).map(|c| c.name.clone()).unwrap_or_default()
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

pub fn list_events(s: &dyn Agenda, a: &Args) -> Out {
    let zone = s.zone();
    let (from, to) = range(a, zone)?;
    let mut rows: Vec<(DateTime<Utc>, Value)> = Vec::new();
    let (mut truncated, mut warning) = (false, None);
    for cal in select(s, calendar_arg(a)?)? {
        let found = events_between(&s.load(cal)?.items, from, to, zone);
        truncated |= found.truncated;
        warning = warning.or(found.warning);
        let name = name_of(s, cal);
        rows.extend(found.occurrences.iter().map(|o| (o.start.instant(zone), json::occurrence(o, &name, zone))));
    }
    rows.sort_by_key(|r| r.0);
    let total = rows.len();
    let events: Vec<Value> = rows.into_iter().take(MAX_EVENTS).map(|r| r.1).collect();
    Ok(json!({ "events": events, "total": total, "truncated": truncated || total > MAX_EVENTS, "warning": warning, "time_zone": zone.name() }))
}

pub fn find_free_slots(s: &dyn Agenda, a: &Args) -> Out {
    let zone = s.zone();
    let day = match when_arg(a, "day", zone)? {
        Some(When::Date(d)) => d,
        _ => return Err("`day` must be a date like 2026-12-31".into()),
    };
    let (open, close) = (clock_arg(a, "from", "08:00")?, clock_arg(a, "to", "20:00")?);
    let min = int_arg(a, "min_minutes", 30)?;
    let start = When::Date(day).instant(zone);
    let end = When::Date(day.succ_opt().unwrap_or(NaiveDate::MAX)).instant(zone);
    let mut all = Vec::new();
    for cal in select(s, calendar_arg(a)?)? {
        all.extend(events_between(&s.load(cal)?.items, start, end, zone).occurrences);
    }
    let slots = free_slots(&all, day, open, close, min, zone);
    let list: Vec<Value> = slots.iter().map(|x| json!({"start": x.start.display(zone), "end": x.end.display(zone)})).collect();
    Ok(json!({ "day": day.to_string(), "free": list, "busy_events": all.iter().filter(|o| !o.all_day).count(), "time_zone": zone.name() }))
}

pub fn list_tasks(s: &dyn Agenda, a: &Args) -> Out {
    let include_done = bool_arg(a, "include_done")?.unwrap_or(false);
    let mut out = Vec::new();
    for cal in select(s, calendar_arg(a)?)? {
        let name = name_of(s, cal);
        out.extend(tasks(&s.load(cal)?.items, include_done, s.zone()).iter().map(|t| json::task(t, &name, s.zone())));
    }
    Ok(json!({ "tasks": out }))
}

pub fn list_conflicts(s: &dyn Agenda, a: &Args) -> Out {
    let mut out = Vec::new();
    for cal in select(s, calendar_arg(a)?)? {
        let name = name_of(s, cal);
        out.extend(s.load(cal)?.conflicts.iter().map(|c| json::conflict(c, &name, s.zone())));
    }
    Ok(json!({ "conflicts": out }))
}
