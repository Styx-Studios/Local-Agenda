//! The JSON the tools and `--json` print. Times are text in the user's zone (`TZ`); all-day
//! events show their *last* day as `end` (inclusive), which is what people and agents expect.

use localagenda_core::recur::Occurrence;
use localagenda_core::{Conflict, Event, Item, Task, When, Zone};
use serde_json::{Value, json};

fn day_before(end: &When) -> When {
    end.plus(chrono::Duration::days(-1))
}

pub fn event(e: &Event, calendar: &str, zone: Zone) -> Value {
    let all_day = e.start.is_date();
    let end = match (&e.end, all_day) {
        (Some(end), true) => Some(day_before(end).display(zone)),
        (Some(end), false) => Some(end.display(zone)),
        (None, true) => Some(e.start.display(zone)),
        (None, false) => None,
    };
    json!({
        "kind": "event", "id": e.uid, "calendar": calendar, "title": e.title,
        "start": e.start.display(zone), "end": end, "all_day": all_day,
        "location": e.location, "notes": e.notes, "recurrence": e.recurrence,
        "reminders_minutes": e.reminders.iter().map(|r| r.minutes_before).collect::<Vec<_>>(),
        "origin": e.origin, "file": e.file,
    })
}

pub fn task(t: &Task, calendar: &str, zone: Zone) -> Value {
    json!({
        "kind": "task", "id": t.uid, "calendar": calendar, "title": t.title,
        "due": t.due.as_ref().map(|d| d.display(zone)), "start": t.start.as_ref().map(|d| d.display(zone)),
        "done": t.done, "completed_at": t.completed_at.as_ref().map(|d| d.display(zone)),
        "priority": t.priority, "notes": t.notes, "recurrence": t.recurrence,
        "origin": t.origin, "file": t.file,
    })
}

pub fn item(i: &Item, calendar: &str, zone: Zone) -> Value {
    match i {
        Item::Event(e) => event(e, calendar, zone),
        Item::Task(t) => task(t, calendar, zone),
    }
}

pub fn occurrence(o: &Occurrence, calendar: &str, zone: Zone) -> Value {
    let end = if o.all_day { day_before(&o.end) } else { o.end.clone() };
    json!({
        "id": o.uid, "calendar": calendar, "title": o.title, "start": o.start.display(zone),
        "end": end.display(zone), "all_day": o.all_day, "recurring": o.recurring,
        "location": o.location, "origin": o.origin,
    })
}

pub fn conflict(c: &Conflict, calendar: &str, zone: Zone) -> Value {
    json!({
        "calendar": calendar, "id": c.uid, "kind": format!("{:?}", c.kind), "suggested_file": c.suggested,
        "versions": c.versions.iter().map(|v| json!({"file": v.file, "item": item(&v.item, calendar, zone)})).collect::<Vec<_>>(),
    })
}
