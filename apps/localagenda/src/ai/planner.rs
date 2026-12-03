//! The calendars as the AI's operations see them: the window's last read of each folder, through
//! the same [`localagenda_ops`] code the MCP server runs. A write is not done here: it is recorded
//! as a [`Change`], shown to the user, and only sent to the calendar thread when they apply it.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use localagenda_core::{Event, Item, Loaded, When, Zone};
use localagenda_ops::{Agenda, CalMeta};

use crate::store::Store;
use crate::worker::{Change, Snapshot};
use crate::{i18n, tl};

/// One change the AI proposed, with the line the user reads before applying it.
#[derive(Debug, Clone, PartialEq)]
pub struct Planned {
    pub path: PathBuf,
    pub change: Change,
    pub summary: String,
}

pub struct Planner<'a> {
    zone: Zone,
    origin: Option<String>,
    slots: Vec<(&'a Path, Option<&'a Snapshot>)>,
    recorded: RefCell<Vec<Planned>>,
}

impl<'a> Planner<'a> {
    pub fn new(store: &'a Store, zone: Zone, origin: Option<String>) -> Self {
        let slots = store.slots.iter().map(|s| (s.path.as_path(), s.snapshot.as_ref())).collect();
        Self { zone, origin, slots, recorded: RefCell::new(Vec::new()) }
    }

    /// The changes recorded so far, in order.
    pub fn take(&self) -> Vec<Planned> {
        self.recorded.take()
    }

    fn slot(&self, cal: usize) -> Result<(&'a Path, &'a Snapshot), String> {
        match self.slots.get(cal) {
            Some((path, Some(snapshot))) => Ok((path, snapshot)),
            Some(_) => Err("that calendar has not been read yet".into()),
            None => Err("no such calendar".into()),
        }
    }

    /// Records a change; refuses a second change to the same file in one proposal (each one is
    /// planned on the same read, so the second would undo or break the first).
    fn record(&self, path: &Path, file: Option<&str>, change: Change, summary: String) -> Result<(), String> {
        let mut recorded = self.recorded.borrow_mut();
        if let Some(file) = file
            && recorded.iter().any(|p| p.path == path && target_file(&p.change) == Some(file))
        {
            return Err("this item already has a change in this proposal: one change per item".into());
        }
        recorded.push(Planned { path: path.to_path_buf(), change, summary });
        Ok(())
    }
}

impl Agenda for Planner<'_> {
    fn zone(&self) -> Zone {
        self.zone
    }

    fn origin(&self) -> Option<&str> {
        self.origin.as_deref()
    }

    fn calendars(&self) -> Vec<CalMeta> {
        self.slots
            .iter()
            .map(|(path, snapshot)| {
                let folder_name = path.file_name().map(|n| n.to_string_lossy().into_owned());
                let (id, name, color) = match snapshot {
                    Some(s) => (s.info.id.clone(), s.info.name.clone(), s.info.color.clone()),
                    None => (path.display().to_string(), folder_name.clone().unwrap_or_default(), None),
                };
                CalMeta {
                    id,
                    name,
                    color,
                    folder: path.display().to_string(),
                    folder_name,
                    // A calendar not read yet cannot be written: there is nothing to plan against.
                    writable: snapshot.is_some(),
                    read_only: snapshot.is_some_and(|s| s.info.read_only),
                    subscription: snapshot.and_then(|s| s.info.subscription.as_ref().map(|x| x.url.clone())),
                }
            })
            .collect()
    }

    /// A calendar not read yet (or that failed to read) is empty here, so one missing folder does
    /// not fail every read; it is not writable either.
    fn load(&self, cal: usize) -> Result<Loaded, String> {
        match self.slots.get(cal) {
            Some((_, Some(snapshot))) => Ok(snapshot.loaded.clone()),
            Some((_, None)) => Ok(Loaded::default()),
            None => Err("no such calendar".into()),
        }
    }

    fn save(&self, cal: usize, item: &Item) -> Result<Item, String> {
        let (path, snapshot) = self.slot(cal)?;
        let previous = item.file().and_then(|f| snapshot.loaded.items.iter().find(|i| i.file() == Some(f))).cloned();
        let summary = describe(item, previous.as_ref(), &snapshot.info.name, self.zone);
        self.record(path, item.file(), Change::Save { item: Box::new(item.clone()), previous: previous.map(Box::new) }, summary)?;
        Ok(item.clone())
    }

    fn trash(&self, cal: usize, file: &str) -> Result<String, String> {
        let (path, snapshot) = self.slot(cal)?;
        let title = snapshot.loaded.items.iter().find(|i| i.file() == Some(file)).map_or(file, Item::title);
        self.record(path, Some(file), Change::Trash { file: file.to_string() }, i18n::tr_fmt("To the trash: {title}", &[("title", title)]))?;
        Ok(format!("{file} (once the user applies the change)"))
    }

    fn read_only_reason(&self) -> &str {
        " here"
    }
}

fn target_file(change: &Change) -> Option<&str> {
    match change {
        Change::Save { item, .. } => item.file(),
        Change::Trash { file } | Change::Restore { file } => Some(file),
    }
}

/// A time as people read it: the date, and the hour when it has one.
pub fn show(when: &When, zone: Zone) -> String {
    match when {
        When::Date(d) => d.format("%Y-%m-%d").to_string(),
        other => other.in_zone(zone).format("%Y-%m-%d %H:%M").to_string(),
    }
}

/// An event's span: `2026-12-04 15:00–16:00`, or the two ends when it crosses days.
fn span(start: &When, end: Option<&When>, zone: Zone) -> String {
    let first = show(start, zone);
    match end {
        Some(end) if !start.is_date() && end.in_zone(zone).date() == start.in_zone(zone).date() => {
            format!("{first}–{}", end.in_zone(zone).format("%H:%M"))
        }
        Some(end) if !start.is_date() => format!("{first} – {}", show(end, zone)),
        _ => first,
    }
}

/// The line the proposal shows for saving `item` over `previous` (none: a new item).
fn describe(item: &Item, previous: Option<&Item>, calendar: &str, zone: Zone) -> String {
    match (item, previous) {
        (Item::Event(e), None) => i18n::tr_fmt(
            "New event: {title} · {when} · {calendar}",
            &[("title", &e.title), ("when", &span(&e.start, e.end.as_ref(), zone)), ("calendar", calendar)],
        ),
        (Item::Task(t), None) => match &t.due {
            Some(due) => {
                i18n::tr_fmt("New task: {title} · due {due} · {calendar}", &[("title", &t.title), ("due", &show(due, zone)), ("calendar", calendar)])
            }
            None => i18n::tr_fmt("New task: {title} · {calendar}", &[("title", &t.title), ("calendar", calendar)]),
        },
        (Item::Task(t), Some(Item::Task(before))) if t.done != before.done => {
            if t.done {
                i18n::tr_fmt("Done: {title}", &[("title", &t.title)])
            } else {
                i18n::tr_fmt("Reopen: {title}", &[("title", &t.title)])
            }
        }
        (Item::Event(e), Some(Item::Event(before))) if e.start != before.start || e.end != before.end => with_fields(
            i18n::tr_fmt("Move: {title} to {when}", &[("title", &before.title), ("when", &span(&e.start, e.end.as_ref(), zone))]),
            &event_fields(e, before),
        ),
        (Item::Event(e), Some(Item::Event(before))) => {
            with_fields(i18n::tr_fmt("Change: {title}", &[("title", &before.title)]), &event_fields(e, before))
        }
        (Item::Task(t), Some(Item::Task(before))) => {
            let mut fields = Vec::new();
            if t.title != before.title {
                fields.push(i18n::tr_fmt("title: {new}", &[("new", &t.title)]));
            }
            if t.due != before.due {
                fields.push(i18n::tr_fmt("due: {new}", &[("new", &t.due.as_ref().map(|d| show(d, zone)).unwrap_or_else(|| "-".into()))]));
            }
            if t.notes != before.notes {
                fields.push(tl!("notes").to_string());
            }
            if t.priority != before.priority {
                fields.push(tl!("priority").to_string());
            }
            if t.recurrence != before.recurrence {
                fields.push(tl!("repetition").to_string());
            }
            if t.reminders != before.reminders {
                fields.push(tl!("reminders").to_string());
            }
            with_fields(i18n::tr_fmt("Change: {title}", &[("title", &before.title)]), &fields)
        }
        (other, _) => i18n::tr_fmt("Change: {title}", &[("title", other.title())]),
    }
}

/// What else an event change touches besides its time, so the user sees every field that changes.
fn event_fields(e: &Event, before: &Event) -> Vec<String> {
    let mut fields = Vec::new();
    if e.title != before.title {
        fields.push(i18n::tr_fmt("title: {new}", &[("new", &e.title)]));
    }
    if e.location != before.location {
        fields.push(i18n::tr_fmt("place: {new}", &[("new", e.location.as_deref().unwrap_or("-"))]));
    }
    if e.notes != before.notes {
        fields.push(tl!("notes").to_string());
    }
    if e.recurrence != before.recurrence {
        fields.push(tl!("repetition").to_string());
    }
    if e.reminders != before.reminders {
        fields.push(tl!("reminders").to_string());
    }
    fields
}

fn with_fields(line: String, fields: &[String]) -> String {
    if fields.is_empty() { line } else { format!("{line} · {}", fields.join(", ")) }
}
