//! The records and enums that cross the boundary, and their conversions from and to the core
//! model. Times are wire strings (crate docs); nothing here has a rule of its own.

use localagenda_core::query::Slot;
use localagenda_core::recur::{Expansion, Occurrence};
use localagenda_core::{
    CalendarInfo, Conflict, ConflictKind, Event, ImportReport, Item, Loaded, RefreshReport, Reminder, SubscriptionStatus, Task, Trashed, Version,
    Warning, When, Zone,
};

use crate::AgendaError;
use crate::wire::{from_wire, opt_from_wire, to_wire};

fn wire_opt(w: &Option<When>) -> Option<String> {
    w.as_ref().map(to_wire)
}

fn wire_list(list: &[When]) -> Vec<String> {
    list.iter().map(to_wire).collect()
}

fn parse_list(list: &[String]) -> Result<Vec<When>, AgendaError> {
    list.iter().map(|s| from_wire(s)).collect()
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CalendarInfoRec {
    pub id: String,
    pub name: String,
    /// `#RRGGBB`, if the user picked one.
    pub color: Option<String>,
    /// Items cannot be changed (marked read-only, or a subscription); the core refuses.
    pub read_only: bool,
    /// The `https://` link of a subscription; `None` for a calendar that is not one.
    pub subscription_url: Option<String>,
    /// How often a subscription is fetched (0 when it is not one).
    pub refresh_minutes: u32,
}

impl From<&CalendarInfo> for CalendarInfoRec {
    fn from(i: &CalendarInfo) -> Self {
        CalendarInfoRec {
            id: i.id.clone(),
            name: i.name.clone(),
            color: i.color.clone(),
            read_only: i.read_only || i.subscription.is_some(),
            subscription_url: i.subscription.as_ref().map(|s| s.url.clone()),
            refresh_minutes: i.subscription.as_ref().map_or(0, |s| s.refresh_minutes),
        }
    }
}

/// When a subscription was last refreshed (Unix seconds) and why the last try failed.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SubscriptionStatusRec {
    pub last_success: Option<i64>,
    pub last_attempt: Option<i64>,
    pub last_error: Option<String>,
}

impl From<SubscriptionStatus> for SubscriptionStatusRec {
    fn from(s: SubscriptionStatus) -> Self {
        SubscriptionStatusRec { last_success: s.last_success, last_attempt: s.last_attempt, last_error: s.last_error }
    }
}

/// What one refresh changed.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RefreshReportRec {
    pub written: Vec<String>,
    pub removed: Vec<String>,
    pub unchanged: u32,
    pub warnings: Vec<String>,
}

impl From<RefreshReport> for RefreshReportRec {
    fn from(r: RefreshReport) -> Self {
        RefreshReportRec { written: r.written, removed: r.removed, unchanged: u32::try_from(r.unchanged).unwrap_or(u32::MAX), warnings: r.warnings }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EventRec {
    /// Empty for a new event: the bridge then makes one.
    pub uid: String,
    /// File name inside the calendar folder; `None` for an event not saved yet.
    pub file: Option<String>,
    pub title: String,
    pub start: String,
    /// Exclusive for all-day events. `None`: one day if all-day, else a point in time.
    pub end: Option<String>,
    pub location: Option<String>,
    pub notes: Option<String>,
    /// The `RRULE` value (`FREQ=WEEKLY;BYDAY=MO`).
    pub recurrence: Option<String>,
    pub exdates: Vec<String>,
    /// Minutes before the start (negative: after), one per alert.
    pub reminders: Vec<i32>,
    pub cancelled: bool,
    /// `X-LOCALAGENDA-ORIGEM`: who created or last changed it, when it was an agent.
    pub origin: Option<String>,
    pub sequence: u32,
    pub last_modified: Option<String>,
}

impl From<&Event> for EventRec {
    fn from(e: &Event) -> Self {
        EventRec {
            uid: e.uid.clone(),
            file: e.file.clone(),
            title: e.title.clone(),
            start: to_wire(&e.start),
            end: wire_opt(&e.end),
            location: e.location.clone(),
            notes: e.notes.clone(),
            recurrence: e.recurrence.clone(),
            exdates: wire_list(&e.exdates),
            reminders: e.reminders.iter().map(|r| r.minutes_before).collect(),
            cancelled: e.cancelled,
            origin: e.origin.clone(),
            sequence: e.sequence,
            last_modified: wire_opt(&e.last_modified),
        }
    }
}

impl EventRec {
    pub(crate) fn into_core(self) -> Result<Event, AgendaError> {
        Ok(Event {
            uid: uid_or_new(self.uid),
            file: self.file,
            title: self.title,
            start: from_wire(&self.start)?,
            end: opt_from_wire(self.end.as_deref())?,
            location: self.location,
            notes: self.notes,
            recurrence: self.recurrence,
            exdates: parse_list(&self.exdates)?,
            reminders: self.reminders.into_iter().map(|minutes_before| Reminder { minutes_before }).collect(),
            cancelled: self.cancelled,
            origin: self.origin,
            sequence: self.sequence,
            last_modified: opt_from_wire(self.last_modified.as_deref())?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TaskRec {
    /// Empty for a new task: the bridge then makes one.
    pub uid: String,
    pub file: Option<String>,
    pub title: String,
    pub notes: Option<String>,
    pub start: Option<String>,
    pub due: Option<String>,
    pub done: bool,
    pub completed_at: Option<String>,
    /// 1 (highest) to 9; `None` when unset.
    pub priority: Option<u8>,
    pub recurrence: Option<String>,
    pub reminders: Vec<i32>,
    pub origin: Option<String>,
    pub sequence: u32,
    pub last_modified: Option<String>,
}

impl From<&Task> for TaskRec {
    fn from(t: &Task) -> Self {
        TaskRec {
            uid: t.uid.clone(),
            file: t.file.clone(),
            title: t.title.clone(),
            notes: t.notes.clone(),
            start: wire_opt(&t.start),
            due: wire_opt(&t.due),
            done: t.done,
            completed_at: wire_opt(&t.completed_at),
            priority: t.priority,
            recurrence: t.recurrence.clone(),
            reminders: t.reminders.iter().map(|r| r.minutes_before).collect(),
            origin: t.origin.clone(),
            sequence: t.sequence,
            last_modified: wire_opt(&t.last_modified),
        }
    }
}

impl TaskRec {
    pub(crate) fn into_core(self) -> Result<Task, AgendaError> {
        Ok(Task {
            uid: uid_or_new(self.uid),
            file: self.file,
            title: self.title,
            notes: self.notes,
            start: opt_from_wire(self.start.as_deref())?,
            due: opt_from_wire(self.due.as_deref())?,
            done: self.done,
            completed_at: opt_from_wire(self.completed_at.as_deref())?,
            priority: self.priority,
            recurrence: self.recurrence,
            reminders: self.reminders.into_iter().map(|minutes_before| Reminder { minutes_before }).collect(),
            origin: self.origin,
            sequence: self.sequence,
            last_modified: opt_from_wire(self.last_modified.as_deref())?,
        })
    }
}

fn uid_or_new(uid: String) -> String {
    if uid.trim().is_empty() { localagenda_core::new_id() } else { uid }
}

/// An event or a task.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum ItemRec {
    Event { event: EventRec },
    Task { task: TaskRec },
}

impl From<&Item> for ItemRec {
    fn from(i: &Item) -> Self {
        match i {
            Item::Event(e) => ItemRec::Event { event: e.into() },
            Item::Task(t) => ItemRec::Task { task: t.into() },
        }
    }
}

/// One concrete time slot of an event, as laid out for a zone.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct OccurrenceRec {
    pub uid: String,
    pub file: Option<String>,
    pub title: String,
    pub all_day: bool,
    /// A date for all-day events (the end is exclusive), else UTC; wire strings.
    pub start: String,
    pub end: String,
    /// The instants in epoch milliseconds (an all-day date is its midnight in the zone asked for).
    pub start_ms: i64,
    pub end_ms: i64,
    pub recurring: bool,
    pub location: Option<String>,
    pub origin: Option<String>,
}

impl OccurrenceRec {
    fn of(o: &Occurrence, zone: Zone) -> OccurrenceRec {
        OccurrenceRec {
            uid: o.uid.clone(),
            file: o.file.clone(),
            title: o.title.clone(),
            all_day: o.all_day,
            start: to_wire(&o.start),
            end: to_wire(&o.end),
            start_ms: o.start.instant(zone).timestamp_millis(),
            end_ms: o.end.instant(zone).timestamp_millis(),
            recurring: o.recurring,
            location: o.location.clone(),
            origin: o.origin.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ExpansionRec {
    pub occurrences: Vec<OccurrenceRec>,
    /// The expansion limit cut the list short.
    pub truncated: bool,
    /// A recurrence rule that could not be read (the event then counts only at its own start).
    pub warning: Option<String>,
}

impl ExpansionRec {
    pub(crate) fn of(x: &Expansion, zone: Zone) -> ExpansionRec {
        ExpansionRec {
            occurrences: x.occurrences.iter().map(|o| OccurrenceRec::of(o, zone)).collect(),
            truncated: x.truncated,
            warning: x.warning.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ConflictKindRec {
    Syncthing,
    OneDrive,
    Generic,
    SameUid,
}

impl From<ConflictKind> for ConflictKindRec {
    fn from(k: ConflictKind) -> Self {
        match k {
            ConflictKind::Syncthing => ConflictKindRec::Syncthing,
            ConflictKind::OneDrive => ConflictKindRec::OneDrive,
            ConflictKind::Generic => ConflictKindRec::Generic,
            ConflictKind::SameUid => ConflictKindRec::SameUid,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct VersionRec {
    pub file: String,
    pub item: ItemRec,
}

impl From<&Version> for VersionRec {
    fn from(v: &Version) -> Self {
        VersionRec { file: v.file.clone(), item: (&v.item).into() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ConflictRec {
    pub uid: String,
    pub kind: ConflictKindRec,
    /// The original file first, then the copies by name.
    pub versions: Vec<VersionRec>,
    /// The file to keep when the user has no opinion.
    pub suggested: String,
}

impl From<&Conflict> for ConflictRec {
    fn from(c: &Conflict) -> Self {
        ConflictRec { uid: c.uid.clone(), kind: c.kind.into(), versions: c.versions.iter().map(Into::into).collect(), suggested: c.suggested.clone() }
    }
}

/// A problem with one file that did not stop the calendar from loading.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct WarningRec {
    pub file: String,
    pub message: String,
}

impl From<&Warning> for WarningRec {
    fn from(w: &Warning) -> Self {
        WarningRec { file: w.file.clone(), message: w.message.clone() }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, uniffi::Record)]
pub struct LoadedRec {
    pub items: Vec<ItemRec>,
    pub conflicts: Vec<ConflictRec>,
    pub warnings: Vec<WarningRec>,
}

impl From<&Loaded> for LoadedRec {
    fn from(l: &Loaded) -> Self {
        LoadedRec {
            items: l.items.iter().map(Into::into).collect(),
            conflicts: l.conflicts.iter().map(Into::into).collect(),
            warnings: l.warnings.iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TrashedRec {
    pub file: String,
    /// What the file holds, when it can still be read.
    pub item: Option<ItemRec>,
}

impl From<&Trashed> for TrashedRec {
    fn from(t: &Trashed) -> Self {
        TrashedRec { file: t.file.clone(), item: t.item.as_ref().map(Into::into) }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, uniffi::Record)]
pub struct ImportReportRec {
    /// File names created in the calendar.
    pub created: Vec<String>,
    /// UIDs already in the calendar: left as they are.
    pub skipped: Vec<String>,
    pub warnings: Vec<String>,
}

impl From<ImportReport> for ImportReportRec {
    fn from(r: ImportReport) -> Self {
        ImportReportRec { created: r.created, skipped: r.skipped, warnings: r.warnings }
    }
}

/// A stretch of free time (wire strings: UTC, or the zone asked for).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SlotRec {
    pub start: String,
    pub end: String,
}

impl From<&Slot> for SlotRec {
    fn from(s: &Slot) -> Self {
        SlotRec { start: to_wire(&s.start), end: to_wire(&s.end) }
    }
}
