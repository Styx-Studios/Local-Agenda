//! The plain data the app and the agents work with. Simple types only (strings, numbers, lists,
//! small enums) so the same shapes cross UniFFI later.

use serde::{Deserialize, Serialize};

use crate::When;

/// A calendar's identity, from `calendar.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarInfo {
    /// Stable id (survives renaming the folder).
    pub id: String,
    pub name: String,
    /// `#RRGGBB`, if the user picked one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Items cannot be created, changed or deleted (the core refuses; the app shows a lock).
    /// Always true for a subscription.
    #[serde(default, skip_serializing_if = "is_false")]
    pub read_only: bool,
    /// The calendar mirrors an `.ics` published at a link; its items are replaced on each refresh.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription: Option<Subscription>,
}

/// Where a subscribed calendar comes from and how often it is fetched again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subscription {
    /// Always `https://` (a `webcal://` link is stored rewritten).
    pub url: String,
    pub refresh_minutes: u32,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// An alert this many minutes before the start (negative: after).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reminder {
    pub minutes_before: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub uid: String,
    /// File name inside the calendar folder; `None` for an event not saved yet.
    pub file: Option<String>,
    pub title: String,
    pub start: When,
    /// Exclusive for all-day events (iCalendar). `None`: one day if all-day, else a point in time.
    pub end: Option<When>,
    pub location: Option<String>,
    pub notes: Option<String>,
    /// The `RRULE` value (`FREQ=WEEKLY;BYDAY=MO`).
    pub recurrence: Option<String>,
    /// Occurrences removed from the recurrence.
    pub exdates: Vec<When>,
    pub reminders: Vec<Reminder>,
    pub cancelled: bool,
    /// `X-LOCALAGENDA-ORIGEM`: who created or last changed it, when it was an agent.
    pub origin: Option<String>,
    pub sequence: u32,
    pub last_modified: Option<When>,
}

impl Event {
    pub fn new(uid: &str, title: &str, start: When) -> Event {
        Event {
            uid: uid.to_string(),
            file: None,
            title: title.to_string(),
            start,
            end: None,
            location: None,
            notes: None,
            recurrence: None,
            exdates: Vec::new(),
            reminders: Vec::new(),
            cancelled: false,
            origin: None,
            sequence: 0,
            last_modified: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub uid: String,
    pub file: Option<String>,
    pub title: String,
    pub notes: Option<String>,
    pub start: Option<When>,
    pub due: Option<When>,
    pub done: bool,
    /// When it was completed (`COMPLETED`), if known.
    pub completed_at: Option<When>,
    /// 1 (highest) to 9; `None` when unset.
    pub priority: Option<u8>,
    pub recurrence: Option<String>,
    pub reminders: Vec<Reminder>,
    pub origin: Option<String>,
    pub sequence: u32,
    pub last_modified: Option<When>,
}

impl Task {
    pub fn new(uid: &str, title: &str) -> Task {
        Task {
            uid: uid.to_string(),
            file: None,
            title: title.to_string(),
            notes: None,
            start: None,
            due: None,
            done: false,
            completed_at: None,
            priority: None,
            recurrence: None,
            reminders: Vec::new(),
            origin: None,
            sequence: 0,
            last_modified: None,
        }
    }
}

/// One entry of a calendar folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Item {
    Event(Event),
    Task(Task),
}

impl Item {
    pub fn uid(&self) -> &str {
        match self {
            Item::Event(e) => &e.uid,
            Item::Task(t) => &t.uid,
        }
    }

    pub fn file(&self) -> Option<&str> {
        match self {
            Item::Event(e) => e.file.as_deref(),
            Item::Task(t) => t.file.as_deref(),
        }
    }

    pub fn title(&self) -> &str {
        match self {
            Item::Event(e) => &e.title,
            Item::Task(t) => &t.title,
        }
    }

    pub(crate) fn set_file(&mut self, file: Option<String>) {
        match self {
            Item::Event(e) => e.file = file,
            Item::Task(t) => t.file = file,
        }
    }

    pub fn set_origin(&mut self, origin: Option<String>) {
        match self {
            Item::Event(e) => e.origin = origin,
            Item::Task(t) => t.origin = origin,
        }
    }
}
