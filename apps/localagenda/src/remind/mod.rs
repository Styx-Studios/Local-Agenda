//! Desktop reminders (phase 4): plan them from the calendars, hand them to the system, and the
//! agent that keeps doing it in the background.
//!
//! - Windows: the next reminders become scheduled toasts ([`windows`]); Windows shows them at their
//!   time with the app closed. The window re-syncs after every change and the agent (`--agent`,
//!   in the tray) after changes made outside the app (a sync client).
//! - Linux: the agent shows each reminder at its time as a desktop notification ([`linux`]).

pub mod agent;
pub mod autostart;
#[cfg_attr(windows, allow(dead_code))]
pub mod firing;
#[cfg(not(windows))]
pub mod linux;
pub mod plan;
pub mod restart;
pub mod text;
#[cfg_attr(not(windows), allow(dead_code))]
pub mod toast;
#[cfg_attr(not(windows), allow(dead_code))]
pub mod tray;
pub mod window;
#[cfg(windows)]
pub mod windows;

use std::fs::OpenOptions;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use localagenda_core::{Item, Zone};

use crate::prefs::{self, Prefs};
use crate::tl;
use plan::{Alarm, CalendarRef};

/// One calendar's items as the planner gets them.
pub struct CalendarItems<'a> {
    pub path: &'a Path,
    pub name: &'a str,
    pub items: &'a [Item],
}

/// The reminders of `calendars` from `now` on, ringing for the folders in `ring`.
pub fn plan_items(calendars: &[CalendarItems<'_>], ring: &[PathBuf], zone: Zone, now: DateTime<Utc>) -> Vec<Alarm> {
    let mut sources = Vec::new();
    for c in calendars {
        let key = c.path.to_string_lossy();
        let cal = CalendarRef { key: &key, name: c.name, ring: ring.iter().any(|r| r == c.path) };
        sources.extend(plan::sources(cal, c.items, now, now + plan::HORIZON, zone));
    }
    plan::plan(&sources, now, plan::HORIZON, plan::CAP)
}

/// Reads every calendar folder of `prefs` and plans their reminders. A folder that cannot be read
/// is skipped (the others still remind) and named in the returned errors.
pub fn plan_folders(prefs: &Prefs, zone: Zone, now: DateTime<Utc>) -> (Vec<Alarm>, Vec<String>) {
    let mut read = Vec::new();
    let mut errors = Vec::new();
    for path in &prefs.calendars {
        match crate::worker::read(path) {
            Ok(snapshot) => read.push((path, snapshot)),
            Err(e) => errors.push(format!("{}: {e}", path.display())),
        }
    }
    let calendars: Vec<CalendarItems<'_>> = read.iter().map(|(path, s)| CalendarItems { path, name: &s.info.name, items: &s.loaded.items }).collect();
    (plan_items(&calendars, &prefs.ring, zone, now), errors)
}

/// The words of the Snooze picker ("10 minutes"), with `{minutes}` left for each choice.
#[cfg(windows)]
fn snooze_label() -> String {
    tl!("{minutes} minutes").to_string()
}

/// Hands `alarms` to the system. Windows: the schedule of toasts is made to match (under a lock
/// shared by the window and the agent, so the two never add the same toast twice). Elsewhere the
/// agent fires them itself, so there is nothing to hand over.
pub fn deliver(alarms: &[Alarm], zone: Zone) -> Result<(), String> {
    #[cfg(windows)]
    {
        let ready: Vec<windows::Ready> =
            alarms.iter().map(|a| windows::Ready::new(a, toast::xml(a, &text::title(a), &text::body(a, zone), &snooze_label()))).collect();
        let _lock = SyncLock::take()?;
        let done = windows::sync(&ready, Utc::now())?;
        log::info!("reminders: {} added, {} removed, {} kept", done.added, done.removed, done.kept);
    }
    #[cfg(not(windows))]
    let _ = (alarms, zone);
    Ok(())
}

/// A test reminder (or alarm) in one minute, from the reminders dialog.
pub fn test(ring: bool, zone: Zone) -> Result<(), String> {
    let at = Utc::now() + chrono::Duration::minutes(1);
    let title = if ring { tl!("Test alarm") } else { tl!("Test reminder") }.to_string();
    let alarm =
        Alarm { id: format!("test|{}", at.timestamp_millis()), at, title, calendar_name: "Local Agenda".into(), start: at, all_day: false, ring };
    #[cfg(windows)]
    {
        let xml = toast::xml(&alarm, &text::title(&alarm), &text::body(&alarm, zone), &snooze_label());
        windows::schedule_test(&windows::Ready::new(&alarm, xml))
    }
    #[cfg(not(windows))]
    {
        // No system schedule here: a short thread waits the minute and shows it.
        let (title, body) = (text::title(&alarm), text::body(&alarm, zone));
        let buttons = linux::Buttons { snooze: tl!("Snooze").to_string(), dismiss: tl!("Dismiss").to_string() };
        std::thread::Builder::new()
            .name("reminder-test".into())
            .spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(60));
                let (tx, _rx) = std::sync::mpsc::channel();
                if let Err(e) = linux::show(&alarm, &title, &body, &buttons, tx) {
                    log::warn!("test reminder: {e}");
                }
            })
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

/// Whether the system lets the app show notifications (Windows' per-app switch); elsewhere it
/// cannot be asked, so yes.
pub fn notifications_allowed() -> bool {
    #[cfg(windows)]
    return windows::allowed();
    #[cfg(not(windows))]
    true
}

/// Registers what the system needs to show the app's notifications (Windows: the AppUserModelID).
pub fn register() {
    #[cfg(windows)]
    if let Err(e) = windows::register(include_bytes!("../../../../assets/app-icon/hicolor/256x256/apps/com.localagenda.app.png")) {
        log::warn!("reminders: cannot register the notification identity: {e}");
    }
}

/// An exclusive lock on a file in the config folder, held until dropped.
struct SyncLock(std::fs::File);

impl SyncLock {
    #[cfg_attr(not(windows), allow(dead_code))]
    fn take() -> Result<SyncLock, String> {
        let file = lock_file("sync.lock")?;
        file.lock().map_err(|e| e.to_string())?;
        Ok(SyncLock(file))
    }
}

impl Drop for SyncLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

fn lock_file(name: &str) -> Result<std::fs::File, String> {
    let dir = prefs::config_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    OpenOptions::new().create(true).truncate(false).write(true).open(dir.join(name)).map_err(|e| e.to_string())
}

/// Whether the agent is running now (it holds its lock while it runs).
pub fn agent_running() -> bool {
    match lock_file(agent::LOCK) {
        Ok(file) => match file.try_lock() {
            Ok(()) => {
                let _ = file.unlock();
                false
            }
            Err(std::fs::TryLockError::WouldBlock) => true,
            Err(std::fs::TryLockError::Error(_)) => false,
        },
        Err(_) => false,
    }
}
