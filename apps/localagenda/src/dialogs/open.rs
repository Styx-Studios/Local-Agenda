//! Ways into the editors: a new item, or an existing one found again in its calendar.

use chrono::{Duration, NaiveDateTime, Timelike};
use localagenda_core::{Item, Task};

use super::{CalForm, Dialog};
use crate::app::LocalApp;
use crate::clock;
use crate::draft::{EventForm, TaskForm};
use crate::entries::Entry;
use crate::views::{Drag, DragKind as Kind, Geo, drag};
use crate::worker::Cmd;

/// A new event on the day the view is on, at the next full hour when that is today, else 09:00.
pub fn new_event(app: &mut LocalApp) {
    let at = if app.date == app.today {
        let now = clock::now(app.zone);
        now.date().and_hms_opt(now.hour(), 0, 0).unwrap_or(now) + Duration::hours(1)
    } else {
        app.date.and_hms_opt(9, 0, 0).unwrap_or_default()
    };
    new_event_at(app, at, false);
}

pub fn new_event_at(app: &mut LocalApp, at: NaiveDateTime, all_day: bool) {
    match app.target_calendar() {
        Some(cal) => app.dialog = Dialog::Event(Box::new(EventForm::new(cal, at, all_day))),
        None => no_writable_calendar(app),
    }
}

pub fn new_task(app: &mut LocalApp) {
    match app.target_calendar() {
        Some(cal) => app.dialog = Dialog::Task(Box::new(TaskForm::new(cal, None))),
        None => no_writable_calendar(app),
    }
}

/// Nothing to put a new item in: with no calendar, make one first; when every calendar is
/// read-only, say so.
fn no_writable_calendar(app: &mut LocalApp) {
    if app.store.slots.is_empty() {
        app.dialog = Dialog::Calendar(CalForm::new_calendar());
    } else {
        app.toast(crate::tl!("Every calendar here is read-only. Make a new calendar to add events and tasks.").to_string(), None);
    }
}

/// Opens the event (the whole series, for a repeating one) an occurrence belongs to.
pub fn edit_entry(app: &mut LocalApp, entry: &Entry) {
    let found = app.store.items(entry.cal).iter().find_map(|item| match item {
        Item::Event(e) if e.uid == entry.occ.uid && e.file == entry.occ.file => Some(e.clone()),
        _ => None,
    });
    if let Some(event) = found {
        app.dialog = Dialog::Event(Box::new(EventForm::from_event(entry.cal, &event, app.zone)));
    }
}

pub fn edit_task(app: &mut LocalApp, cal: usize, task: &Task) {
    app.dialog = Dialog::Task(Box::new(TaskForm::from_task(cal, task, app.zone)));
}

/// The event (the whole series) an occurrence belongs to, as it is in its calendar now.
pub fn event_of(app: &LocalApp, entry: &Entry) -> Option<localagenda_core::Event> {
    app.store.items(entry.cal).iter().find_map(|item| match item {
        Item::Event(e) if e.uid == entry.occ.uid && e.file == entry.occ.file => Some(e.clone()),
        _ => None,
    })
}

/// A new event from `start` to `end` (what a drag on an empty slot makes).
pub fn new_event_range(app: &mut LocalApp, start: NaiveDateTime, end: NaiveDateTime) {
    new_event_at(app, start, false);
    if let Dialog::Event(form) = &mut app.dialog {
        form.end_date = end.format("%Y-%m-%d").to_string();
        form.end_time = end.format("%H:%M").to_string();
    }
}

/// Applies a drag in the time grid that ended with the pointer at `to`.
pub fn finish_drag(app: &mut LocalApp, drag: &Drag, geo: &Geo, to: egui::Pos2) {
    // A drag never changes an event of a read-only calendar (the grid does not start one either).
    if let Kind::Move(entry) | Kind::Resize(entry) = &drag.kind
        && app.is_read_only(entry.cal)
    {
        return;
    }
    let target = geo.target(drag, to);
    let midnight = |minutes: i64| geo.days[target.day.min(geo.days.len() - 1)].and_hms_opt(0, 0, 0).unwrap_or_default() + Duration::minutes(minutes);
    let changed = match &drag.kind {
        Kind::Create => return new_event_range(app, midnight(target.start), midnight(target.end)),
        Kind::Move(entry) => event_of(app, entry).map(|e| drag::shifted(&e, geo.shift_of(drag, to))).map(|e| (entry.cal, e)),
        Kind::Resize(entry) => {
            let (_, end) = entry.minutes_on(entry.start.date());
            event_of(app, entry).map(|e| (entry.cal, drag::resized(&e, target.end - i64::from(end), app.zone)))
        }
    };
    let Some((cal, event)) = changed else { return };
    let Some(path) = app.store.slots.get(cal).map(|s| s.path.clone()) else { return };
    app.send(Cmd::Save { path, item: Box::new(Item::Event(event)) });
}
