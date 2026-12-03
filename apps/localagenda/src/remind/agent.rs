//! `localagenda --agent`: the reminders agent, a second mode of the same program with no window.
//! It starts with the system when "Run in the background" is on, keeps one instance (a lock in the
//! config folder), and every few seconds:
//!
//! - re-plans when a calendar folder or the preferences changed (a sync client wrote a file, the
//!   window saved an event, a calendar was switched to ring), and at least every half hour;
//! - Windows: hands the plan to the system's schedule of toasts; the tray icon opens the window;
//! - Linux: shows the reminders that fall due, and their snoozes.
//!
//! Switching "Run in the background" off in the window makes the agent quit on its next tick.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use chrono::Utc;

use super::plan::Alarm;
use super::tray::TrayCmd;
use crate::prefs::{self, Prefs};
use crate::{clock, i18n, tl};

/// The lock file the running agent holds.
pub const LOCK: &str = "agent.lock";
/// How often the agent looks at the folders (and, on Linux, at the clock).
const TICK: Duration = Duration::from_secs(15);
/// A re-plan at least this often, so the horizon keeps moving with nothing changed.
const REPLAN: Duration = Duration::from_secs(30 * 60);

/// Runs the agent until it is told to stop. The exit code: 0 also when another agent already runs.
pub fn run() -> i32 {
    let lock = match super::lock_file(LOCK) {
        Ok(file) => file,
        Err(e) => {
            log::error!("agent: cannot open its lock: {e}");
            return 1;
        }
    };
    match lock.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => return 0,
        Err(std::fs::TryLockError::Error(e)) => {
            log::error!("agent: cannot take its lock: {e}");
            return 1;
        }
    }
    let prefs = Prefs::load_from(&prefs::prefs_path());
    if !prefs.background {
        return 0;
    }
    i18n::set_language(&prefs.language);
    super::register();

    let (tx, rx) = channel::<TrayCmd>();
    #[cfg(windows)]
    let _tray = super::tray::spawn(
        super::tray::Labels {
            tooltip: tl!("Local Agenda reminders").to_string(),
            open: tl!("Open Local Agenda").to_string(),
            quit: tl!("Stop reminders").to_string(),
        },
        tx.clone(),
    );
    let _keep_open = tx;
    let mut state = State::new();
    // The first plan at once: a sign-in or a switch-on must not wait a tick.
    state.tick(&prefs);
    loop {
        match rx.recv_timeout(TICK) {
            Ok(TrayCmd::Open) => open_window(),
            Ok(TrayCmd::Quit) => break,
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {}
        }
        let prefs = Prefs::load_from(&prefs::prefs_path());
        if !prefs.background {
            break;
        }
        state.tick(&prefs);
    }
    let _ = lock.unlock();
    0
}

/// Starts the window (a click on the tray icon).
fn open_window() {
    match std::env::current_exe() {
        Ok(exe) => {
            if let Err(e) = std::process::Command::new(exe).spawn() {
                log::warn!("agent: cannot open the window: {e}");
            }
        }
        Err(e) => log::warn!("agent: cannot find its program: {e}"),
    }
}

/// What the agent remembers between ticks.
struct State {
    seen: Option<u64>,
    planned: Option<Instant>,
    schedule: Vec<Alarm>,
    #[cfg(not(windows))]
    linux: LinuxFiring,
}

impl State {
    fn new() -> State {
        State {
            seen: None,
            planned: None,
            schedule: Vec::new(),
            #[cfg(not(windows))]
            linux: LinuxFiring::new(),
        }
    }

    fn tick(&mut self, prefs: &Prefs) {
        i18n::set_language(&prefs.language);
        let zone = clock::system_zone();
        let now_seen = fingerprint(prefs);
        let stale = self.planned.is_none_or(|t| t.elapsed() >= REPLAN);
        if self.seen != Some(now_seen) || stale {
            let (alarms, errors) = super::plan_folders(prefs, zone, Utc::now());
            for e in &errors {
                log::warn!("agent: {e}");
            }
            if let Err(e) = super::deliver(&alarms, zone) {
                log::warn!("agent: reminders not handed to the system: {e}");
            }
            self.schedule = alarms;
            self.seen = Some(now_seen);
            self.planned = Some(Instant::now());
        }
        #[cfg(not(windows))]
        self.linux.fire(&self.schedule, zone);
    }
}

/// Everything a re-plan depends on: each folder's files, and the preferences that change the plan
/// or its words.
fn fingerprint(prefs: &Prefs) -> u64 {
    let mut h = DefaultHasher::new();
    for path in &prefs.calendars {
        path.hash(&mut h);
        crate::worker::fingerprint(path).hash(&mut h);
    }
    prefs.ring.hash(&mut h);
    prefs.language.hash(&mut h);
    h.finish()
}

/// Linux: shows what falls due, keeps the snoozes, and remembers what it showed.
#[cfg(not(windows))]
struct LinuxFiring {
    fired: super::firing::Fired,
    snoozes: Vec<Alarm>,
    snoozed_tx: std::sync::mpsc::Sender<Alarm>,
    snoozed_rx: std::sync::mpsc::Receiver<Alarm>,
}

#[cfg(not(windows))]
impl LinuxFiring {
    fn path() -> std::path::PathBuf {
        prefs::config_dir().join("shown-reminders.json")
    }

    fn new() -> LinuxFiring {
        let (snoozed_tx, snoozed_rx) = channel();
        LinuxFiring { fired: super::firing::Fired::load(&Self::path()), snoozes: Vec::new(), snoozed_tx, snoozed_rx }
    }

    fn fire(&mut self, schedule: &[Alarm], zone: localagenda_core::Zone) {
        let now = Utc::now();
        while let Ok(alarm) = self.snoozed_rx.try_recv() {
            self.snoozes.push(super::firing::snoozed(&alarm, now));
        }
        let all: Vec<Alarm> = schedule.iter().chain(self.snoozes.iter()).cloned().collect();
        let due: Vec<Alarm> = super::firing::due(&all, &self.fired, now).into_iter().cloned().collect();
        if due.is_empty() {
            return;
        }
        let buttons = super::linux::Buttons { snooze: tl!("Snooze").to_string(), dismiss: tl!("Dismiss").to_string() };
        for alarm in &due {
            if let Err(e) = super::linux::show(alarm, &super::text::title(alarm), &super::text::body(alarm, zone), &buttons, self.snoozed_tx.clone())
            {
                log::warn!("agent: cannot show a reminder: {e}");
            }
            self.fired.insert(alarm);
        }
        self.snoozes.retain(|s| !self.fired.contains(&s.id));
        self.fired.prune(now);
        if let Err(e) = self.fired.save(&Self::path()) {
            log::warn!("agent: cannot save the shown reminders: {e}");
        }
    }
}
