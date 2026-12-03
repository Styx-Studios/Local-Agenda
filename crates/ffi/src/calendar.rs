//! One open calendar: the core's `Calendar` over a folder callback, with its index and the last
//! loaded items, behind one lock. Queries (`events_between`, `tasks`, `free_slots`) answer from
//! the last load and load first when there is none; any change drops it, so the next question
//! reads the folder again (cheap: the index skips files whose stamp did not change).

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use chrono::NaiveDate;
use localagenda_core::query::{events_between, free_slots, tasks};
use localagenda_core::{Calendar, Index, Item, Loaded, Warning, When};

use crate::AgendaError;
use crate::dir::{CallbackDir, DirCallback};
use crate::records::{
    CalendarInfoRec, ConflictRec, EventRec, ExpansionRec, ImportReportRec, LoadedRec, RefreshReportRec, SlotRec, SubscriptionStatusRec, TaskRec,
    TrashedRec,
};
use crate::wire::{clock, from_wire, zone};

struct State {
    cal: Calendar,
    index: Index,
    loaded: Option<Loaded>,
    /// Set when the index could not be saved on the last load (it is only a cache: reported, not fatal).
    index_warning: Option<Warning>,
}

impl State {
    /// Read the folder, save the index, remember the result.
    fn refresh(&mut self) -> Result<&Loaded, AgendaError> {
        let loaded = self.cal.load(Some(&mut self.index))?;
        self.index_warning = self.index.save().err().map(|e| Warning { file: "index".to_string(), message: format!("the index was not saved: {e}") });
        Ok(self.loaded.insert(loaded))
    }

    fn current(&mut self) -> Result<&Loaded, AgendaError> {
        if self.loaded.is_none() {
            self.refresh()?;
        }
        self.loaded.as_ref().ok_or_else(|| AgendaError::Io { reason: "the calendar could not be loaded".to_string() })
    }

    fn changed(&mut self) {
        self.loaded = None;
    }
}

/// A calendar folder opened through a [`DirCallback`].
#[derive(uniffi::Object)]
pub struct AgendaCalendar {
    state: Mutex<State>,
}

fn make_index(path: Option<String>) -> Index {
    path.map_or_else(Index::in_memory, |p| Index::open(Path::new(&p)))
}

#[uniffi::export]
impl AgendaCalendar {
    /// Open the calendar in `dir`. `label` names it in messages and gives the fallback name
    /// (its last path segment, the folder's name). `index_path` is a file in app-private storage
    /// for the parse cache; `None` keeps the cache in memory only.
    #[uniffi::constructor]
    pub fn open(dir: Arc<dyn DirCallback>, label: String, index_path: Option<String>) -> Result<Arc<AgendaCalendar>, AgendaError> {
        let cal = Calendar::open_in(Arc::new(CallbackDir::new(dir)), &label)?;
        Ok(Arc::new(AgendaCalendar { state: Mutex::new(State { cal, index: make_index(index_path), loaded: None, index_warning: None }) }))
    }

    /// Make the folder behind `dir` a calendar (writes `calendar.json`).
    #[uniffi::constructor]
    pub fn create(
        dir: Arc<dyn DirCallback>,
        label: String,
        name: String,
        color: Option<String>,
        index_path: Option<String>,
    ) -> Result<Arc<AgendaCalendar>, AgendaError> {
        let cal = Calendar::create_in(Arc::new(CallbackDir::new(dir)), &label, &name, color.as_deref())?;
        Ok(Arc::new(AgendaCalendar { state: Mutex::new(State { cal, index: make_index(index_path), loaded: None, index_warning: None }) }))
    }

    /// Make the (empty) folder behind `dir` a calendar subscribed to `url` (`https://` or
    /// `webcal://`). It is read-only; its items come with the first [`AgendaCalendar::apply_subscription`].
    #[uniffi::constructor]
    pub fn create_subscription(
        dir: Arc<dyn DirCallback>,
        label: String,
        name: String,
        color: Option<String>,
        url: String,
        refresh_minutes: u32,
        index_path: Option<String>,
    ) -> Result<Arc<AgendaCalendar>, AgendaError> {
        let cal = Calendar::create_subscription_in(Arc::new(CallbackDir::new(dir)), &label, &name, color.as_deref(), &url, refresh_minutes)?;
        Ok(Arc::new(AgendaCalendar { state: Mutex::new(State { cal, index: make_index(index_path), loaded: None, index_warning: None }) }))
    }

    /// Mark the calendar read-only, or writable again (refused for a subscription).
    pub fn set_read_only(&self, read_only: bool) -> Result<CalendarInfoRec, AgendaError> {
        let mut st = self.lock();
        st.cal.set_read_only(read_only)?;
        Ok(CalendarInfoRec::from(st.cal.info()))
    }

    /// When the subscription was last refreshed, and why the last try failed.
    pub fn subscription_status(&self) -> SubscriptionStatusRec {
        self.lock().cal.subscription_status().into()
    }

    /// Whether the subscription should be fetched at `now` (Unix seconds).
    pub fn refresh_due(&self, now: i64) -> bool {
        self.lock().cal.refresh_due(now)
    }

    /// Replace the items with those of a downloaded `.ics`; refused (nothing touched) when it is
    /// too big or not a calendar.
    pub fn apply_subscription(&self, text: String, now: i64) -> Result<RefreshReportRec, AgendaError> {
        let mut st = self.lock();
        st.changed();
        Ok(st.cal.apply_subscription(&text, now)?.into())
    }

    /// Note a failed refresh (the items stay as they were).
    pub fn subscription_failed(&self, why: String, now: i64) -> Result<(), AgendaError> {
        Ok(self.lock().cal.subscription_failed(&why, now)?)
    }

    pub fn info(&self) -> CalendarInfoRec {
        CalendarInfoRec::from(self.lock().cal.info())
    }

    /// Rename or recolor the calendar (rewrites `calendar.json`).
    pub fn set_info(&self, name: String, color: Option<String>) -> Result<CalendarInfoRec, AgendaError> {
        let mut st = self.lock();
        st.cal.set_info(&name, color.as_deref())?;
        Ok(CalendarInfoRec::from(st.cal.info()))
    }

    /// Read the whole folder (broken files become warnings; conflict copies are reported).
    pub fn load(&self) -> Result<LoadedRec, AgendaError> {
        let mut st = self.lock();
        let mut rec = LoadedRec::from(st.refresh()?);
        rec.warnings.extend(st.index_warning.iter().map(Into::into));
        Ok(rec)
    }

    /// Every occurrence of every event touching `[from, to)`, in time order, laid out for `zone`
    /// (an IANA name). `from` and `to` are wire strings; a plain instant (`...Z`) is the usual.
    pub fn events_between(&self, from: String, to: String, zone_name: String) -> Result<ExpansionRec, AgendaError> {
        let zone = zone(&zone_name)?;
        let (from, to) = (from_wire(&from)?.instant(zone), from_wire(&to)?.instant(zone));
        let mut st = self.lock();
        let found = events_between(&st.current()?.items, from, to, zone);
        Ok(ExpansionRec::of(&found, zone))
    }

    /// The tasks, open ones first (by due date), done ones after when `include_done`.
    pub fn tasks(&self, include_done: bool, zone_name: String) -> Result<Vec<TaskRec>, AgendaError> {
        let zone = zone(&zone_name)?;
        let mut st = self.lock();
        Ok(tasks(&st.current()?.items, include_done, zone).iter().map(TaskRec::from).collect())
    }

    /// Create or update an event (a new one has `file = None`); returns what is in the folder.
    pub fn save_event(&self, event: EventRec) -> Result<EventRec, AgendaError> {
        match self.save(Item::Event(event.into_core()?))? {
            Item::Event(e) => Ok(EventRec::from(&e)),
            Item::Task(_) => Err(wrong_kind()),
        }
    }

    /// Create or update a task (a new one has `file = None`); returns what is in the folder.
    pub fn save_task(&self, task: TaskRec) -> Result<TaskRec, AgendaError> {
        match self.save(Item::Task(task.into_core()?))? {
            Item::Task(t) => Ok(TaskRec::from(&t)),
            Item::Event(_) => Err(wrong_kind()),
        }
    }

    /// Move an item's file to the trash; returns its name there.
    pub fn trash(&self, file: String) -> Result<String, AgendaError> {
        let mut st = self.lock();
        st.changed();
        Ok(st.cal.trash(&file)?)
    }

    pub fn list_trash(&self) -> Result<Vec<TrashedRec>, AgendaError> {
        Ok(self.lock().cal.list_trash()?.iter().map(Into::into).collect())
    }

    /// Bring a file back from the trash; returns its name in the calendar.
    pub fn restore(&self, trashed: String) -> Result<String, AgendaError> {
        let mut st = self.lock();
        st.changed();
        Ok(st.cal.restore(&trashed)?)
    }

    /// Delete everything in the trash for good; returns how many files went.
    pub fn empty_trash(&self) -> Result<u32, AgendaError> {
        let mut st = self.lock();
        st.changed();
        Ok(u32::try_from(st.cal.empty_trash()?).unwrap_or(u32::MAX))
    }

    pub fn conflicts(&self) -> Result<Vec<ConflictRec>, AgendaError> {
        let mut st = self.lock();
        Ok(st.current()?.conflicts.iter().map(Into::into).collect())
    }

    /// Settle the conflict of `uid` by keeping the version in file `keep`; the rest goes to the trash.
    pub fn resolve_conflict(&self, uid: String, keep: String) -> Result<(), AgendaError> {
        let mut st = self.lock();
        let found = st.refresh()?.conflicts.iter().find(|c| c.uid == uid && c.versions.iter().any(|v| v.file == keep)).cloned();
        let conflict = found.ok_or_else(|| AgendaError::NotFound { reason: format!("no conflict of {uid} has a version in {keep}") })?;
        st.changed();
        Ok(st.cal.resolve_conflict(&conflict, &keep)?)
    }

    /// Add the events and tasks of an `.ics` text; `origin` marks them as made by an agent.
    pub fn import_ics(&self, text: String, origin: Option<String>) -> Result<ImportReportRec, AgendaError> {
        let mut st = self.lock();
        st.changed();
        Ok(st.cal.import_ics(&text, origin.as_deref())?.into())
    }

    /// The calendar (or only `files`) as one `.ics`, conflict copies left out.
    pub fn export_ics(&self, files: Option<Vec<String>>) -> Result<String, AgendaError> {
        Ok(self.lock().cal.export_ics(files.as_deref())?)
    }

    /// Free stretches of at least `min_minutes` on `day` (`2026-12-01`) between `from` and `to`
    /// (`HH:MM`, wall clock in the zone). Timed events block; all-day events do not.
    pub fn free_slots(&self, day: String, from: String, to: String, min_minutes: u32, zone_name: String) -> Result<Vec<SlotRec>, AgendaError> {
        let zone = zone(&zone_name)?;
        let When::Date(day) = from_wire(&day)? else { return Err(AgendaError::invalid(format!("`{day}` is not a date like 2026-12-31"))) };
        let (open, close) = (clock(&from)?, clock(&to)?);
        let start = When::Date(day).instant(zone);
        let end = When::Date(day.succ_opt().unwrap_or(NaiveDate::MAX)).instant(zone);
        let mut st = self.lock();
        let all = events_between(&st.current()?.items, start, end, zone).occurrences;
        Ok(free_slots(&all, day, open, close, i64::from(min_minutes), zone).iter().map(Into::into).collect())
    }
}

impl AgendaCalendar {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn save(&self, item: Item) -> Result<Item, AgendaError> {
        let mut st = self.lock();
        st.changed();
        Ok(st.cal.save(&item)?)
    }
}

fn wrong_kind() -> AgendaError {
    AgendaError::Io { reason: "the core returned another kind of item than the one saved".to_string() }
}
