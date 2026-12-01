//! The operations that change a calendar. Every one checks that the calendar may be written,
//! marks the item with the session's origin, and never deletes: cancelling moves to the trash.

use localagenda_core::{Event, Item, Task, new_id};
use serde_json::json;

use super::edit::{apply_times, check_recurrence, opt_text, reminders};
use super::{Args, Out, bool_arg, calendar_arg, req_str, str_arg, when_arg};
use crate::json;
use crate::session::Session;

fn event_of(item: Item) -> Result<Event, String> {
    match item {
        Item::Event(e) => Ok(e),
        Item::Task(t) => Err(format!("`{}` is a task, not an event", t.uid)),
    }
}

pub fn create_event(s: &Session, a: &Args) -> Out {
    let entry = s.writable(calendar_arg(a)?)?;
    let title = req_str(a, "title")?;
    let start = when_arg(a, "start", s.zone)?.ok_or("missing `start`")?;
    let mut e = Event::new(&new_id(), title.trim(), start);
    apply_times(&mut e, a, s.zone)?;
    e.location = opt_text(a, "location")?.flatten();
    e.notes = opt_text(a, "notes")?.flatten();
    e.recurrence = opt_text(a, "recurrence")?.flatten().map(|r| r.trim_start_matches("RRULE:").to_string());
    e.reminders = reminders(a)?.unwrap_or_default();
    e.origin = s.origin.clone();
    check_recurrence(&e, s.zone)?;
    let saved = entry.cal.save(&Item::Event(e)).map_err(|x| x.to_string())?;
    Ok(json!({ "created": item_json(&saved, entry.cal.info().name.as_str(), s) }))
}

pub fn update_event(s: &Session, a: &Args) -> Out {
    let (entry, item) = s.find(req_str(a, "id")?, calendar_arg(a)?)?;
    s.check_writable(entry)?;
    let mut e = event_of(item)?;
    if let Some(t) = str_arg(a, "title")? {
        if t.trim().is_empty() {
            return Err("`title` cannot be empty".into());
        }
        e.title = t.trim().to_string();
    }
    apply_times(&mut e, a, s.zone)?;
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
    check_recurrence(&e, s.zone)?;
    e.origin = s.origin.clone();
    let saved = entry.cal.save(&Item::Event(e)).map_err(|x| x.to_string())?;
    Ok(json!({ "updated": item_json(&saved, entry.cal.info().name.as_str(), s) }))
}

/// `update_event` with only the time fields: the shortcut for "move it to ...".
pub fn move_event(s: &Session, a: &Args) -> Out {
    req_str(a, "start")?;
    let only_times: Args = a
        .iter()
        .filter(|(k, _)| matches!(k.as_str(), "id" | "calendar" | "start" | "end" | "all_day"))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    update_event(s, &only_times).map(|v| json!({ "moved": v["updated"] }))
}

pub fn cancel_event(s: &Session, a: &Args) -> Out {
    let (entry, item) = s.find(req_str(a, "id")?, calendar_arg(a)?)?;
    s.check_writable(entry)?;
    let e = event_of(item)?;
    let file = e.file.as_deref().ok_or("the event has no file")?;
    let trashed_as = entry.cal.trash(file).map_err(|x| x.to_string())?;
    Ok(
        json!({ "cancelled": e.uid, "title": e.title, "moved_to_trash_as": trashed_as, "note": "nothing was deleted: the file is in the calendar's .lixeira folder" }),
    )
}

pub fn create_task(s: &Session, a: &Args) -> Out {
    let entry = s.writable(calendar_arg(a)?)?;
    let mut t = Task::new(&new_id(), req_str(a, "title")?.trim());
    t.due = when_arg(a, "due", s.zone)?;
    t.notes = opt_text(a, "notes")?.flatten();
    t.recurrence = opt_text(a, "recurrence")?.flatten().map(|r| r.trim_start_matches("RRULE:").to_string());
    t.reminders = reminders(a)?.unwrap_or_default();
    if let Some(p) = a.get("priority").filter(|v| !v.is_null()) {
        t.priority =
            Some(p.as_u64().and_then(|n| u8::try_from(n).ok()).filter(|n| (1..=9).contains(n)).ok_or("`priority` must be 1 (highest) to 9")?);
    }
    t.origin = s.origin.clone();
    let saved = entry.cal.save(&Item::Task(t)).map_err(|x| x.to_string())?;
    Ok(json!({ "created": item_json(&saved, entry.cal.info().name.as_str(), s) }))
}

pub fn complete_task(s: &Session, a: &Args) -> Out {
    let (entry, item) = s.find(req_str(a, "id")?, calendar_arg(a)?)?;
    s.check_writable(entry)?;
    let Item::Task(mut t) = item else { return Err(format!("`{}` is an event, not a task", item.uid())) };
    let reopen = bool_arg(a, "undo")?.unwrap_or(false);
    if t.done == !reopen {
        return Ok(json!({ "unchanged": item_json(&Item::Task(t), entry.cal.info().name.as_str(), s) }));
    }
    t.done = !reopen;
    t.completed_at = None;
    t.origin = s.origin.clone();
    let saved = entry.cal.save(&Item::Task(t)).map_err(|x| x.to_string())?;
    Ok(json!({ "completed": item_json(&saved, entry.cal.info().name.as_str(), s) }))
}

fn item_json(i: &Item, calendar: &str, s: &Session) -> serde_json::Value {
    json::item(i, calendar, s.zone)
}
