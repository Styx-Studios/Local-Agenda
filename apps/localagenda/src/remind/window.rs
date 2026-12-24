//! The window's side of the reminders: it re-plans from what it has read whenever a calendar
//! changes (or the ring switches, or the language) and hands the plan to the system on a thread of
//! its own (WinRT calls can be slow). On Windows that alone keeps the reminders going, even with
//! the agent off; the agent covers changes made while the window is closed.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use chrono::Utc;
use localagenda_core::Zone;

use super::plan::Alarm;
use super::restart::{self, AtStart};
use super::{CalendarItems, plan_items};
use crate::store::{STUCK_AFTER, Store};
use crate::tl;

/// A re-plan at least this often while the window is open.
const REPLAN: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, Clone, PartialEq, Eq)]
struct Key {
    generation: u64,
    ring: Vec<PathBuf>,
    language: String,
}

/// At the window's start: registers the notification identity and, when the agent should run,
/// makes sure the one running is this version: it starts one when none runs (it was stopped from
/// the tray), and asks an older one to restart (an update installed while it ran). True when an
/// agent from 0.9 or older runs: only the window can stop it ([`super::restart::OldAgent`]). The
/// slow part runs on a thread: it never delays the window.
pub fn start(background: bool) -> bool {
    let dir = crate::prefs::config_dir();
    let agent = restart::agent_version(&dir);
    let action = restart::at_start(background, super::agent_running(), agent.as_deref(), env!("CARGO_PKG_VERSION"));
    let spawned = std::thread::Builder::new().name("reminders-start".into()).spawn(move || {
        super::register();
        match action {
            AtStart::Nothing | AtStart::StopOld => {}
            AtStart::Start => {
                if let Err(e) = super::autostart::start_agent() {
                    log::warn!("reminders: cannot start the agent: {e}");
                }
            }
            AtStart::Restart => {
                log::info!("reminders: the agent runs {} — asking it to restart", agent.as_deref().unwrap_or("?"));
                let asked = super::autostart::program().and_then(|program| restart::request_restart(&dir, &program));
                if let Err(e) = asked {
                    log::warn!("reminders: cannot ask the agent to restart: {e}");
                }
            }
        }
    });
    if let Err(e) = spawned {
        log::warn!("reminders: {e}");
    }
    action == AtStart::StopOld
}

pub struct Reminders {
    /// Talks to the system (false in tests: they never touch the registry or the toasts).
    live: bool,
    key: Option<Key>,
    planned_at: Option<Instant>,
    /// The current plan, earliest first (the dialog lists the next ones).
    pub plan: Vec<Alarm>,
    /// The last delivery's failure, for the dialog.
    pub error: Option<String>,
    tx: Sender<Result<(), String>>,
    rx: Receiver<Result<(), String>>,
    /// The thread that delivers, and since when.
    delivery: Option<(JoinHandle<()>, Instant)>,
    /// A plan made while a delivery was running: delivered when that one ends.
    again: bool,
}

impl Reminders {
    pub fn new(live: bool) -> Reminders {
        let (tx, rx) = channel();
        Reminders { live, key: None, planned_at: None, plan: Vec::new(), error: None, tx, rx, delivery: None, again: false }
    }

    /// Call every frame: re-plans when something it depends on changed, once the reads settled.
    pub fn step(&mut self, store: &Store, ring: &[PathBuf], language: &str, zone: Zone) {
        self.take_delivery();
        if store.busy() || store.slots.iter().any(|s| s.loading) {
            return;
        }
        let key = Key { generation: store.generation, ring: ring.to_vec(), language: language.to_string() };
        let stale = self.planned_at.is_none_or(|t| t.elapsed() >= REPLAN);
        if self.key.as_ref() == Some(&key) && !stale {
            if self.again && self.delivery.is_none() {
                self.again = false;
                self.deliver(zone);
            }
            return;
        }
        let calendars: Vec<CalendarItems<'_>> = store
            .slots
            .iter()
            .filter_map(|s| s.snapshot.as_ref().map(|snap| CalendarItems { path: &s.path, name: &snap.info.name, items: &snap.loaded.items }))
            .collect();
        self.plan = plan_items(&calendars, ring, zone, Utc::now());
        self.key = Some(key);
        self.planned_at = Some(Instant::now());
        if self.delivery.is_some() {
            self.again = true;
        } else {
            self.deliver(zone);
        }
    }

    fn deliver(&mut self, zone: Zone) {
        if !self.live {
            return;
        }
        let plan = self.plan.clone();
        self.start(move || super::deliver(&plan, zone));
    }

    /// Whether the system is being given the plan now: the old reminders go away before the new ones are in. One that
    /// is stuck does not count (it waits for the agent's lock, which may never be let go), nor one that broke down.
    pub fn delivering(&self) -> bool {
        self.delivery.as_ref().is_some_and(|(thread, since)| !thread.is_finished() && since.elapsed() < STUCK_AFTER)
    }

    /// Takes the result of the delivery that ended.
    fn take_delivery(&mut self) {
        if self.delivery.take_if(|(thread, _)| thread.is_finished()).is_none() {
            return;
        }
        // The result is sent before the thread ends.
        self.error = match self.rx.try_recv() {
            Ok(result) => result.err(),
            Err(_) => {
                log::error!("the thread that delivers the reminders broke down");
                Some(tl!("The reminders thread stopped.").to_string())
            }
        };
    }

    /// A delivery that ends when the test says so.
    #[cfg(test)]
    pub fn held_open(&mut self) -> Sender<Result<(), String>> {
        let (answer, answered) = channel();
        self.start(move || answered.recv().unwrap_or(Ok(())));
        answer
    }

    fn start(&mut self, work: impl FnOnce() -> Result<(), String> + Send + 'static) {
        let tx = self.tx.clone();
        let spawned = spawn_in_language("reminders-sync", move || {
            let _ = tx.send(work());
        });
        match spawned {
            Ok(thread) => self.delivery = Some((thread, Instant::now())),
            Err(e) => self.error = Some(e.to_string()),
        }
    }
}

/// A thread that speaks the caller's language: the language is per thread, and the notifications'
/// words must be the window's.
fn spawn_in_language<T: Send + 'static>(name: &str, f: impl FnOnce() -> T + Send + 'static) -> std::io::Result<std::thread::JoinHandle<T>> {
    let lang = crate::i18n::current();
    std::thread::Builder::new().name(name.into()).spawn(move || {
        crate::i18n::set_lang(lang);
        f()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_delivery_thread_writes_in_the_windows_language() {
        crate::i18n::set_language("pt-br");
        let words = spawn_in_language("t", || crate::tl!("Snooze").to_string()).unwrap().join().unwrap();
        crate::i18n::set_language("en");
        assert_eq!(words, "Adiar");
    }

    fn wait(reminders: &Reminders) {
        let end = Instant::now() + Duration::from_secs(20);
        while reminders.delivering() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// "Delivering" that never ends would hold an update for ever, and every later plan with it.
    #[test]
    fn a_delivery_that_broke_down_is_not_running_for_ever() {
        let mut reminders = Reminders::new(false);
        reminders.start(|| panic!("the system's side broke down"));
        wait(&reminders);
        assert!(!reminders.delivering());
        reminders.step(&Store::new(&egui::Context::default()), &[], "en", Zone::UTC);
        assert!(reminders.error.is_some(), "nobody was told");
        let answer = reminders.held_open();
        assert!(reminders.delivering(), "and the next plan goes");
        reminders.delivery.as_mut().unwrap().1 = Instant::now().checked_sub(STUCK_AFTER).unwrap();
        assert!(!reminders.delivering(), "stuck");
        answer.send(Ok(())).unwrap();
    }
}
