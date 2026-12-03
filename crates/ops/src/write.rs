//! The operations that change a calendar. Every one checks that the calendar may be written,
//! marks the item with the agenda's origin, and never deletes: cancelling moves to the trash.

use localagenda_core::{Event, Item, Task, new_id};
use serde_json::json;

use crate::args::{bool_arg, calendar_arg, req_str, str_arg, when_arg};
use crate::edit::{apply_times, check_recurrence, opt_text, reminders};
use crate::{Agenda, Args, Out, check_writable, find, json, writable};

fn event_of(item: Item) -> Result<Event, String> {
    match item {
        Item::Event(e) => Ok(e),
        Item::Task(t) => Err(format!("`{}` is a task, not an event", t.uid)),
    }
}

pub fn create_event(s: &dyn Agenda, a: &Args) -> Out {
    let cal = writable(s, calendar_arg(a)?)?;
    let title = req_str(a, "title")?;
    let start = when_arg(a, "start", s.zone())?.ok_or("missing `start`")?;
    let mut e = Event::new(&new_id(), title.trim(), start);
    apply_times(&mut e, a, s.zone())?;
    e.location = opt_text(a, "location")?.flatten();
    e.notes = opt_text(a, "notes")?.flatten();
    e.recurrence = opt_text(a, "recurrence")?.flatten().map(|r| r.trim_start_matches("RRULE:").to_string());
    e.reminders = reminders(a)?.unwrap_or_default();
    e.origin = s.origin().map(str::to_string);
    check_recurrence(&e, s.zone())?;
    let saved = s.save(cal, &Item::Event(e))?;
    Ok(json!({ "created": item_json(&saved, cal, s) }))
}

pub fn update_event(s: &dyn Agenda, a: &Args) -> Out {
    let (cal, item) = find(s, req_str(a, "id")?, calendar_arg(a)?)?;
    check_writable(s, cal)?;
    let mut e = event_of(item)?;
    if let Some(t) = str_arg(a, "title")? {
        if t.trim().is_empty() {
            return Err("`title` cannot be empty".into());
        }
        e.title = t.trim().to_string();
    }
    apply_times(&mut e, a, s.zone())?;
    if let Some(v) = opt_text(a, "location")? {
        e.location = v;
    }
    if let Some(v) = opt_text(a, "notes")? {
        e.notes = v;
    }
    if let Some(v) = opt_text(a, "recurrence")? {
        let rule = v.map(|r| r.trim_start_matches("RRULE:").to_string());
        // Only a new rule drops the cancelled dates; sending the same rule again keeps them.
        if rule != e.recurrence {
            e.recurrence = rule;
            e.exdates.clear();
        }
    }
    if let Some(r) = reminders(a)? {
        e.reminders = r;
    }
    check_recurrence(&e, s.zone())?;
    e.origin = s.origin().map(str::to_string);
    let saved = s.save(cal, &Item::Event(e))?;
    Ok(json!({ "updated": item_json(&saved, cal, s) }))
}

/// `update_event` with only the time fields: the shortcut for "move it to ...".
pub fn move_event(s: &dyn Agenda, a: &Args) -> Out {
    req_str(a, "start")?;
    let only_times: Args = a
        .iter()
        .filter(|(k, _)| matches!(k.as_str(), "id" | "calendar" | "start" | "end" | "all_day"))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    update_event(s, &only_times).map(|v| json!({ "moved": v["updated"] }))
}

pub fn cancel_event(s: &dyn Agenda, a: &Args) -> Out {
    let (cal, item) = find(s, req_str(a, "id")?, calendar_arg(a)?)?;
    check_writable(s, cal)?;
    let e = event_of(item)?;
    let file = e.file.as_deref().ok_or("the event has no file")?;
    let trashed_as = s.trash(cal, file)?;
    Ok(
        json!({ "cancelled": e.uid, "title": e.title, "moved_to_trash_as": trashed_as, "note": "nothing was deleted: the file is in the calendar's .lixeira folder" }),
    )
}

pub fn create_task(s: &dyn Agenda, a: &Args) -> Out {
    let cal = writable(s, calendar_arg(a)?)?;
    let mut t = Task::new(&new_id(), req_str(a, "title")?.trim());
    t.due = when_arg(a, "due", s.zone())?;
    t.notes = opt_text(a, "notes")?.flatten();
    t.recurrence = opt_text(a, "recurrence")?.flatten().map(|r| r.trim_start_matches("RRULE:").to_string());
    t.reminders = reminders(a)?.unwrap_or_default();
    if let Some(p) = a.get("priority").filter(|v| !v.is_null()) {
        t.priority =
            Some(p.as_u64().and_then(|n| u8::try_from(n).ok()).filter(|n| (1..=9).contains(n)).ok_or("`priority` must be 1 (highest) to 9")?);
    }
    t.origin = s.origin().map(str::to_string);
    let saved = s.save(cal, &Item::Task(t))?;
    Ok(json!({ "created": item_json(&saved, cal, s) }))
}

pub fn complete_task(s: &dyn Agenda, a: &Args) -> Out {
    let (cal, item) = find(s, req_str(a, "id")?, calendar_arg(a)?)?;
    check_writable(s, cal)?;
    let Item::Task(mut t) = item else { return Err(format!("`{}` is an event, not a task", item.uid())) };
    let reopen = bool_arg(a, "undo")?.unwrap_or(false);
    if t.done == !reopen {
        return Ok(json!({ "unchanged": item_json(&Item::Task(t), cal, s) }));
    }
    t.done = !reopen;
    t.completed_at = None;
    t.origin = s.origin().map(str::to_string);
    let saved = s.save(cal, &Item::Task(t))?;
    Ok(json!({ "completed": item_json(&saved, cal, s) }))
}

fn item_json(i: &Item, cal: usize, s: &dyn Agenda) -> serde_json::Value {
    let name = s.calendars().get(cal).map(|c| c.name.clone()).unwrap_or_default();
    json::item(i, &name, s.zone())
}
