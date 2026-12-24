//! `localagenda --agent`: the reminders agent, a second mode of the same program with no window.
//! It starts with the system when "Run in the background" is on, keeps one instance (a lock in the
//! config folder), and every few seconds:
//!
//! - re-plans when a calendar folder or the preferences changed (a sync client wrote a file, the
//!   window saved an event, a calendar was switched to ring), and at least every half hour;
//! - Windows: hands the plan to the system's schedule of toasts;
//! - Linux: shows the reminders that fall due, and their snoozes;
//! - both: keeps an icon in the tray (where the desktop has one) that opens the window.
//!
//! Switching "Run in the background" off in the window makes the agent quit on its next tick. An
//! update that replaces the program makes it start the new one and quit ([`super::restart`]).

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
    if cfg!(test) {
        return 1;
    }
    let lock = match super::lock_file(LOCK) {
        Ok(file) => file,
        Err(e) => {
            log::error!("agent: cannot open its lock: {e}");
            return 1;
        }
    };
    match take_lock(&lock) {
        Ok(true) => {}
        Ok(false) => return 0,
        Err(e) => {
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
    let dir = prefs::config_dir();
    if let Err(e) = super::restart::write_version(&dir, env!("CARGO_PKG_VERSION")) {
        log::warn!("agent: cannot write its version: {e}");
    }
    // A request left from before this agent started is not for it.
    let _ = super::restart::take_request(&dir);
    let mut binary = match super::autostart::program() {
        Ok(program) => Some(super::restart::Binary::new(program)),
        Err(e) => {
            log::warn!("agent: cannot find its program, so it will not follow updates: {e}");
            None
        }
    };

    let (tx, rx) = channel::<TrayCmd>();
    let tray = super::tray::spawn(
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
        let asked = super::restart::take_request(&dir);
        let replaced = binary.as_mut().is_some_and(super::restart::Binary::replaced);
        if replaced || asked.is_some() {
            let program = asked.and_then(|r| r.program).or_else(|| binary.as_ref().map(|b| b.path().to_path_buf()));
            let Some(program) = program else {
                log::warn!("agent: asked to restart, but its program is unknown");
                state.tick(&prefs);
                continue;
            };
            log::info!("agent: restarting from {}", program.display());
            let _ = lock.unlock();
            match super::autostart::start_agent_from(&program) {
                Ok(()) => {
                    drop(tray);
                    return 0;
                }
                Err(e) => {
                    log::warn!("agent: cannot start the new program, staying: {e}");
                    if lock.try_lock().is_err() {
                        return 0;
                    }
                    if let Some(binary) = binary.as_mut() {
                        binary.accept();
                    }
                }
            }
        }
        state.tick(&prefs);
    }
    let _ = lock.unlock();
    0
}

/// How long a starting agent keeps trying a held lock: a window that asks whether an agent runs
/// holds it for a moment, and so does an agent that is handing over to the new program.
const LOCK_TRIES: u32 = 30;
const LOCK_PAUSE: Duration = Duration::from_millis(100);

/// Takes the agent's lock; `false` when another agent keeps it.
fn take_lock(lock: &std::fs::File) -> std::io::Result<bool> {
    for _ in 0..LOCK_TRIES {
        match lock.try_lock() {
            Ok(()) => return Ok(true),
            Err(std::fs::TryLockError::WouldBlock) => std::thread::sleep(LOCK_PAUSE),
            Err(std::fs::TryLockError::Error(e)) => return Err(e),
        }
    }
    Ok(false)
}

/// Starts the window (a click on the tray icon).
fn open_window() {
    if cfg!(test) {
        return;
    }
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
