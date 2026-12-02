//! Ways into the editors: a new item, or an existing one found again in its calendar.

use chrono::{Duration, NaiveDateTime, Timelike};
use localagenda_core::{Item, Task};

use super::{CalForm, Dialog};
use crate::app::LocalApp;
use crate::clock;
use crate::draft::{EventForm, TaskForm};
use crate::entries::Entry;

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
        // Nothing to put it in yet: make a calendar first.
        None => app.dialog = Dialog::Calendar(CalForm::new_calendar()),
    }
}

pub fn new_task(app: &mut LocalApp) {
    match app.target_calendar() {
        Some(cal) => app.dialog = Dialog::Task(Box::new(TaskForm::new(cal, None))),
        None => app.dialog = Dialog::Calendar(CalForm::new_calendar()),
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
