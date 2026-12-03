//! The window's side of the reminders: it re-plans from what it has read whenever a calendar
//! changes (or the ring switches, or the language) and hands the plan to the system on a thread of
//! its own (WinRT calls can be slow). On Windows that alone keeps the reminders going, even with
//! the agent off; the agent covers changes made while the window is closed.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use chrono::Utc;
use localagenda_core::Zone;

use super::plan::Alarm;
use super::{CalendarItems, plan_items};
use crate::store::Store;

/// A re-plan at least this often while the window is open.
const REPLAN: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, Clone, PartialEq, Eq)]
struct Key {
    generation: u64,
    ring: Vec<PathBuf>,
    language: String,
}

/// At the window's start: registers the notification identity and, when the agent should run and
/// does not (it was stopped from the tray), starts it again. On a thread: it never delays the window.
pub fn start(background: bool) {
    let spawned = std::thread::Builder::new().name("reminders-start".into()).spawn(move || {
        super::register();
        if background
            && !super::agent_running()
            && let Err(e) = super::autostart::start_agent()
        {
            log::warn!("reminders: cannot start the agent: {e}");
        }
    });
    if let Err(e) = spawned {
        log::warn!("reminders: {e}");
    }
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
    delivering: bool,
    /// A plan made while a delivery was running: delivered when that one ends.
    again: bool,
}

impl Reminders {
    pub fn new(live: bool) -> Reminders {
        let (tx, rx) = channel();
        Reminders { live, key: None, planned_at: None, plan: Vec::new(), error: None, tx, rx, delivering: false, again: false }
    }

    /// Call every frame: re-plans when something it depends on changed, once the reads settled.
    pub fn step(&mut self, store: &Store, ring: &[PathBuf], language: &str, zone: Zone) {
        while let Ok(result) = self.rx.try_recv() {
            self.delivering = false;
            self.error = result.err();
        }
        if store.busy() || store.slots.iter().any(|s| s.loading) {
            return;
        }
        let key = Key { generation: store.generation, ring: ring.to_vec(), language: language.to_string() };
        let stale = self.planned_at.is_none_or(|t| t.elapsed() >= REPLAN);
        if self.key.as_ref() == Some(&key) && !stale {
            if self.again && !self.delivering {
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
        if self.delivering {
            self.again = true;
        } else {
            self.deliver(zone);
        }
    }

    fn deliver(&mut self, zone: Zone) {
        if !self.live {
            return;
        }
        let (plan, tx) = (self.plan.clone(), self.tx.clone());
        let spawned = spawn_in_language("reminders-sync", move || {
            let _ = tx.send(super::deliver(&plan, zone));
        });
        match spawned {
            Ok(_) => self.delivering = true,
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
}
