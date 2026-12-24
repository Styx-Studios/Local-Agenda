//! The application state: the calendars, what the window is showing, the open dialog. Drawing
//! lives in [`crate::frame`] (the window), [`crate::views`] and [`crate::dialogs`]; this file holds
//! the data and the operations the drawing code calls.

use std::path::PathBuf;
use std::time::Instant;

use chrono::NaiveDate;
use craft_update::updater::Updater;
use egui::Color32;
use localagenda_core::{Item, Zone};

use crate::colors::calendar_color;
use crate::dialogs::Dialog;
use crate::entries::{self, Entry};
use crate::pickers::Pickers;
use crate::prefs::{Prefs, WindowSize, prefs_path};
use crate::range::{self, View};
use crate::store::Store;
use crate::suite_entry::APP;
use crate::worker::Cmd;
use crate::{clock, i18n};

/// How long the preferences the disk refused wait for another try.
const PREFS_RETRY: std::time::Duration = std::time::Duration::from_secs(10);

/// What fills the central area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// The agenda, day, week or month view (see [`LocalApp::view`]).
    Calendar,
    Tasks,
    Trash,
    Conflicts,
}

/// What the folder picker was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickFor {
    /// List an existing folder.
    Add,
    /// The folder a new calendar is made in (the open dialog takes the answer).
    NewCalendar,
    /// The folder a subscription is made in (the open dialog takes the answer).
    Subscription,
}

/// What the "Undo" of the line at the bottom takes back.
#[derive(Debug, Clone, PartialEq)]
pub enum Undo {
    /// An item sent to the trash (calendar folder, its name in the trash).
    Restore(PathBuf, String),
    /// A batch of changes the AI made, as the changes that take it back.
    Batch(Vec<(PathBuf, crate::worker::Change)>),
}

/// A line at the bottom, with an optional "Undo".
pub struct Toast {
    pub text: String,
    pub undo: Option<Undo>,
    pub until: Instant,
}

/// The visible entries of a range, kept while nothing they depend on changes.
#[derive(Default)]
struct EntryCache {
    key: Option<(NaiveDate, NaiveDate, u64, Option<usize>)>,
    entries: Vec<Entry>,
}

pub struct LocalApp {
    pub updater: Updater,
    pub pickers: Pickers,
    pub frame: craft_window::Frame,
    pub about_open: bool,
    pub prefs: Prefs,
    /// Where the preferences are saved (`None` in tests that must not touch the disk).
    pub prefs_file: Option<PathBuf>,
    pub store: Store,
    pub zone: Zone,
    pub page: Page,
    pub view: View,
    /// The day the calendar views are on.
    pub date: NaiveDate,
    pub today: NaiveDate,
    pub dialog: Dialog,
    pub toast: Option<Toast>,
    pub pick_for: Option<PickFor>,
    /// The time grid scrolls to the working hours (or now) on the next frame.
    pub scroll_grid: bool,
    /// A drag in the time grid that has started and not ended.
    pub drag: Option<crate::views::Drag>,
    /// Where the time grid was drawn in the last frame (tests aim the mouse with it).
    #[cfg(test)]
    pub last_geo: Option<crate::views::Geo>,
    pub had_focus: bool,
    /// The window as it is now; written to the preferences when the window closes.
    pub window: WindowSize,
    cache: EntryCache,
    /// What the file has.
    saved: Prefs,
    /// What the file refused, and when: tried again after a while, or when the app closes.
    pub refused: Option<(Prefs, Instant)>,
    /// What the bar was given to say about it.
    refusal_notice: Option<String>,
    /// Whether the app talks to the system: only the one `main` opens.
    live: bool,
    /// The plan of reminders and its delivery to the system.
    pub reminders: crate::remind::window::Reminders,
    /// What the Reminders dialog shows about the system, read when it opens.
    pub reminder_status: ReminderStatus,
    /// What the "Run in the background" switch does to the system (only recorded in tests).
    pub background: crate::remind::autostart::Switch,
    /// An agent from 0.9 or older being stopped: while set, the file says the background is off.
    pub old_agent: Option<crate::remind::restart::OldAgent>,
    /// The suite's command palette (Ctrl+K and the search icon).
    pub palette: craft_palette::Palette,
    /// The AI chat and its connection (nothing is read or sent until the user opens it).
    pub ai: crate::ai::Ai,
}

/// The system's side of the reminders, as last asked (`None`: not asked yet).
#[derive(Debug, Default, Clone, Copy)]
pub struct ReminderStatus {
    pub agent_running: Option<bool>,
    pub notifications: Option<bool>,
}

/// The updater, on the app's own folders.
#[cfg(not(test))]
fn new_updater() -> Updater {
    Updater::new(&APP, env!("CARGO_PKG_VERSION"))
}

/// A test's updater keeps its files (the window lock, a waiting update) in the test's folder and asks nobody.
#[cfg(test)]
fn new_updater() -> Updater {
    let paths = craft_update::Paths::under(&crate::testutil::tempdir("updater"));
    Updater::new(&APP, env!("CARGO_PKG_VERSION")).with_paths(paths).with_source(std::sync::Arc::new(|| Ok(None)))
}

impl LocalApp {
    /// The window's app, on the user's preferences. The only one that talks to the system.
    pub fn new(cc: &eframe::CreationContext<'_>, frame: craft_window::Frame) -> Self {
        crate::fonts::install(&cc.egui_ctx);
        // Linux: the desktop's light/dark choice, which winit does not report.
        craft_desktop_theme::follow(&cc.egui_ctx);
        Self::build(&cc.egui_ctx, frame, Some(prefs_path()), clock::system_zone(), true)
    }

    /// An app that leaves the system's notifications, the registry, the autostart and the agent alone.
    #[cfg(test)]
    pub fn with(ctx: &egui::Context, frame: craft_window::Frame, prefs_file: Option<PathBuf>, zone: Zone) -> Self {
        Self::build(ctx, frame, prefs_file, zone, false)
    }

    /// The app on `prefs_file` (read now), reading every listed calendar in the background. `live`: the reminders and
    /// the background switch reach the system.
    fn build(ctx: &egui::Context, frame: craft_window::Frame, prefs_file: Option<PathBuf>, zone: Zone, live: bool) -> Self {
        let prefs = prefs_file.as_deref().map(Prefs::load_from).unwrap_or_default();
        i18n::set_language(&prefs.language);
        // The suite's icons are SVGs; the theme is the saved mode (Automatic follows the OS).
        egui_extras::install_image_loaders(ctx);
        ctx.set_theme(crate::suite::preference(prefs.mode()));
        let mut store = Store::new(ctx);
        for path in &prefs.calendars {
            store.add(path.clone());
        }
        let today = clock::today(zone);
        let window = prefs.window.unwrap_or(WindowSize::FIRST);
        let old_agent = (live && crate::remind::window::start(prefs.background))
            .then(|| crate::remind::restart::OldAgent::new(std::time::Instant::now(), Box::new(crate::remind::agent_running)));
        let background =
            if live { crate::remind::autostart::Switch::System } else { crate::remind::autostart::Switch::Record { autostart: false, starts: 0 } };
        Self {
            updater: new_updater(),
            pickers: Pickers::default(),
            frame,
            about_open: false,
            view: View::from_id(&prefs.view),
            saved: prefs.clone(),
            refused: None,
            refusal_notice: None,
            prefs,
            prefs_file,
            store,
            zone,
            page: Page::Calendar,
            date: today,
            today,
            dialog: Dialog::None,
            toast: None,
            pick_for: None,
            scroll_grid: true,
            drag: None,
            #[cfg(test)]
            last_geo: None,
            had_focus: true,
            window,
            cache: EntryCache::default(),
            live,
            reminders: crate::remind::window::Reminders::new(live),
            reminder_status: ReminderStatus::default(),
            background,
            old_agent,
            palette: craft_palette::Palette::default(),
            ai: crate::ai::Ai::default(),
        }
    }

    /// The calendar the views are limited to, as an index (`None`: all of them).
    pub fn selected(&self) -> Option<usize> {
        self.prefs.selected.as_ref().and_then(|p| self.store.index_of(p))
    }

    /// The calendars the views draw.
    pub fn visible(&self) -> Vec<usize> {
        match self.selected() {
            Some(i) => vec![i],
            None => (0..self.store.slots.len()).collect(),
        }
    }

    /// The calendar new items go to: the selected one, else the first; never a read-only one.
    pub fn target_calendar(&self) -> Option<usize> {
        self.selected().filter(|&i| !self.is_read_only(i)).or_else(|| (0..self.store.slots.len()).find(|&i| !self.is_read_only(i)))
    }

    /// Whether the calendar at `index` refuses changes (marked read-only, or a subscription).
    /// A calendar not read yet counts as writable: the core refuses anyway if it is not.
    pub fn is_read_only(&self, index: usize) -> bool {
        self.store.slots.get(index).and_then(|s| s.snapshot.as_ref()).is_some_and(|s| s.info.read_only || s.info.subscription.is_some())
    }

    pub fn color_of(&self, index: usize) -> Color32 {
        let stored = self.store.slots.get(index).and_then(|s| s.snapshot.as_ref()).and_then(|s| s.info.color.clone());
        calendar_color(stored.as_deref(), index)
    }

    pub fn name_of(&self, index: usize) -> String {
        let Some(slot) = self.store.slots.get(index) else { return String::new() };
        match &slot.snapshot {
            Some(s) => s.info.name.clone(),
            None => slot.path.file_name().map_or_else(|| slot.path.display().to_string(), |n| n.to_string_lossy().into_owned()),
        }
    }

    /// The days `[from, to)` the current calendar view covers.
    pub fn range(&self) -> (NaiveDate, NaiveDate) {
        range::range_for(self.view, self.date, self.prefs.first_weekday())
    }

    /// The events of the visible calendars in the current range.
    pub fn entries(&mut self) -> &[Entry] {
        let (from, to) = self.range();
        let key = (from, to, self.store.generation, self.selected());
        if self.cache.key != Some(key) {
            let visible = self.visible();
            let sources: Vec<(usize, &[Item])> = visible.iter().map(|&i| (i, self.store.items(i))).collect();
            self.cache.entries = entries::collect(&sources, from, to, self.zone);
            self.cache.key = Some(key);
        }
        &self.cache.entries
    }

    pub fn send(&mut self, cmd: Cmd) {
        self.store.send(cmd);
    }

    pub fn set_view(&mut self, view: View) {
        self.view = view;
        self.page = Page::Calendar;
        self.scroll_grid = true;
        self.prefs.view = view.id().to_string();
    }

    pub fn go_today(&mut self) {
        self.date = self.today;
        self.scroll_grid = true;
    }

    /// Follows the window's size and maximized state; when the window is closing, they go to the
    /// preferences (saved right after). A minimized window keeps the size it had before.
    pub fn track_window(&mut self, viewport: &egui::ViewportInfo) {
        let (rect, maximized, minimized, closing) = (viewport.inner_rect, viewport.maximized, viewport.minimized, viewport.close_requested());
        if minimized != Some(true) {
            if let Some(maximized) = maximized {
                self.window.maximized = maximized;
            }
            // The restored size: a maximized window's rect is the screen's.
            if maximized == Some(false)
                && let Some(rect) = rect.filter(|r| r.width() >= 1.0 && r.height() >= 1.0)
            {
                self.window.width = rect.width().round() as u32;
                self.window.height = rect.height().round() as u32;
            }
        }
        if closing {
            self.prefs.window = Some(self.window);
        }
    }

    /// Whether the reminders talk to the system (not in tests).
    pub fn reminders_live(&self) -> bool {
        self.live
    }

    /// Opens File > Reminders, asking the system what the dialog shows about it.
    pub fn open_reminders(&mut self) {
        self.reminder_status = if self.reminders_live() {
            ReminderStatus { agent_running: Some(crate::remind::agent_running()), notifications: Some(crate::remind::notifications_allowed()) }
        } else {
            ReminderStatus::default()
        };
        self.dialog = Dialog::Reminders;
    }

    /// Saves the preferences when they changed. Called every frame, so the same ones are not tried
    /// again at once after a refusal.
    pub fn save_prefs(&mut self) {
        let disk = self.prefs_on_disk();
        if self.refused.as_ref().is_some_and(|(prefs, at)| *prefs == disk && at.elapsed() < PREFS_RETRY) {
            return;
        }
        // The frame waits for the disk: it insists only with a file that was fine until now.
        let insist = self.refused.is_none();
        self.write_prefs(disk, insist);
    }

    /// Saves the preferences as the user has them, whatever was refused before and whichever agent
    /// is being stopped: the app is ending.
    pub fn save_prefs_now(&mut self) {
        self.write_prefs(self.prefs.clone(), true);
    }

    /// Like [`Self::save_prefs_now`], in the little time the end of the session gives: one try, and none when these
    /// same preferences were refused since `phase` began.
    pub fn save_prefs_once(&mut self, phase: Instant) {
        if self.refused.as_ref().is_some_and(|(prefs, at)| *prefs == self.prefs && *at >= phase) {
            return;
        }
        self.write_prefs(self.prefs.clone(), false);
    }

    fn write_prefs(&mut self, disk: Prefs, insist: bool) {
        if disk == self.saved {
            self.nothing_refused();
            return;
        }
        let save = if insist { Prefs::save_to } else { Prefs::save_once_to };
        if let Some(file) = &self.prefs_file
            && let Err(e) = save(&disk, file)
        {
            log::warn!("preferences not saved ({}): {e}", file.display());
            // Said once, not at every try.
            if self.refused.is_none() {
                let notice = i18n::tr_fmt("the preferences were not saved ({error})", &[("error", &e.to_string())]);
                self.refusal_notice = Some(notice.clone());
                self.store.failure = Some(notice);
            }
            self.refused = Some((disk, Instant::now()));
            return;
        }
        self.nothing_refused();
        self.saved = disk;
    }

    /// The file has the preferences: the notice leaves the bar, unless another failure took its place there, and the
    /// next refusal is said again.
    fn nothing_refused(&mut self) {
        self.refused = None;
        if let Some(notice) = self.refusal_notice.take()
            && self.store.failure.as_ref() == Some(&notice)
        {
            self.store.failure = None;
        }
    }

    /// The preferences as the file gets them: the background reads off while an old agent is being
    /// stopped (it quits only on that), whatever the window shows.
    fn prefs_on_disk(&self) -> Prefs {
        let mut disk = self.prefs.clone();
        if self.old_agent.is_some() {
            disk.background = false;
        }
        disk
    }

    /// Call every frame, before saving the preferences: ends the stop of an old agent once it has
    /// gone (or had its time, or the window is closing) and, with the background on, starts this
    /// version's agent in its place.
    pub fn step_old_agent(&mut self, closing: bool) {
        let Some(old) = &mut self.old_agent else { return };
        if !closing && !old.over(std::time::Instant::now()) {
            return;
        }
        self.old_agent = None;
        if self.prefs.background && !closing {
            // The file must say on before the new agent reads it.
            self.save_prefs();
            if let Err(e) = self.background.apply(true) {
                log::warn!("reminders: cannot start the agent: {e}");
            }
        }
    }
}
