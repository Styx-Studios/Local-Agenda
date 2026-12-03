//! The calendars the window shows: the list of folders, what was last read of each, and the
//! channel to the [`worker`](crate::worker) thread that does the reading and writing.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use localagenda_core::Item;

use crate::worker::{self, BatchKind, Change, Cmd, Reply, Snapshot};

/// How often the folders are looked at for changes made by a sync tool.
pub const POLL_EVERY: Duration = Duration::from_secs(10);

pub struct Slot {
    pub path: PathBuf,
    /// The last good read (kept while a newer one is on its way, or when it failed).
    pub snapshot: Option<Snapshot>,
    pub error: Option<String>,
    pub loading: bool,
}

/// An item that was just moved to the trash, so the app can offer "Undo".
pub struct Trashed {
    pub path: PathBuf,
    pub trashed: String,
    pub title: String,
}

/// A batch that just ran, so the app can offer to undo it.
pub struct Applied {
    pub undo: Vec<(PathBuf, Change)>,
    pub done: usize,
    pub kind: BatchKind,
}

pub struct Store {
    pub slots: Vec<Slot>,
    tx: Sender<Cmd>,
    rx: Receiver<Reply>,
    /// Commands sent whose `Finished` has not come back.
    pending: usize,
    last_check: Instant,
    /// Bumped whenever a read replaced a snapshot: views cache what they derive from it.
    pub generation: u64,
    pub last_trashed: Option<Trashed>,
    pub last_applied: Option<Applied>,
    /// The latest failure of a change, for the status line.
    pub failure: Option<String>,
}

impl Store {
    pub fn new(ctx: &egui::Context) -> Store {
        let (cmd_tx, cmd_rx) = channel();
        let (reply_tx, reply_rx) = channel();
        let ctx = ctx.clone();
        let spawned =
            std::thread::Builder::new().name("calendar-io".into()).spawn(move || worker::run(cmd_rx, reply_tx, move || ctx.request_repaint()));
        if let Err(e) = spawned {
            log::error!("cannot start the calendar thread: {e}");
        }
        Store {
            slots: Vec::new(),
            tx: cmd_tx,
            rx: reply_rx,
            pending: 0,
            last_check: Instant::now(),
            generation: 0,
            last_trashed: None,
            last_applied: None,
            failure: None,
        }
    }

    pub fn send(&mut self, cmd: Cmd) {
        if let Cmd::Load(path) = &cmd
            && let Some(slot) = self.slot_mut(path)
        {
            slot.loading = true;
        }
        if self.tx.send(cmd).is_ok() {
            self.pending += 1;
        } else {
            self.failure = Some("the calendar thread stopped".into());
        }
    }

    /// Lists a folder (a no-op when it is listed) and reads it.
    pub fn add(&mut self, path: PathBuf) {
        if self.index_of(&path).is_none() {
            self.slots.push(Slot { path: path.clone(), snapshot: None, error: None, loading: false });
        }
        self.send(Cmd::Load(path));
    }

    pub fn remove(&mut self, path: &Path) {
        self.slots.retain(|s| s.path != path);
        self.generation += 1;
    }

    pub fn index_of(&self, path: &Path) -> Option<usize> {
        self.slots.iter().position(|s| s.path == path)
    }

    fn slot_mut(&mut self, path: &Path) -> Option<&mut Slot> {
        self.slots.iter_mut().find(|s| s.path == path)
    }

    pub fn busy(&self) -> bool {
        self.pending > 0
    }

    /// The items of the calendar at `index` (empty until it is read).
    pub fn items(&self, index: usize) -> &[Item] {
        self.slots.get(index).and_then(|s| s.snapshot.as_ref()).map_or(&[], |s| &s.loaded.items)
    }

    /// Takes the replies that came in. Call it every frame.
    pub fn poll(&mut self) {
        while let Ok(reply) = self.rx.try_recv() {
            match reply {
                Reply::Loaded(path, result) => {
                    self.generation += 1;
                    if let Some(slot) = self.slot_mut(&path) {
                        slot.loading = false;
                        match result {
                            Ok(snapshot) => (slot.snapshot, slot.error) = (Some(*snapshot), None),
                            Err(message) => slot.error = Some(message),
                        }
                    }
                }
                Reply::Failed(message) => self.failure = Some(message),
                Reply::Trashed { path, trashed, title } => self.last_trashed = Some(Trashed { path, trashed, title }),
                Reply::Applied { undo, done, kind } => self.last_applied = Some(Applied { undo, done, kind }),
                Reply::Finished => self.pending = self.pending.saturating_sub(1),
            }
        }
    }

    /// Asks the worker to re-read the folders that changed; at most once per [`POLL_EVERY`]
    /// unless `force` (the window just got focus).
    pub fn check(&mut self, force: bool) {
        if !force && self.last_check.elapsed() < POLL_EVERY {
            return;
        }
        self.last_check = Instant::now();
        if self.pending == 0 && !self.slots.is_empty() {
            let paths = self.slots.iter().map(|s| s.path.clone()).collect();
            self.send(Cmd::Check(paths));
        }
    }

    /// Waits until every command sent so far was answered (tests, and the start-up of the
    /// kittest smoke).
    #[cfg(test)]
    pub fn settle(&mut self) {
        let end = Instant::now() + Duration::from_secs(20);
        while self.pending > 0 && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
            self.poll();
        }
        self.poll();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{tempdir, write_event};

    #[test]
    fn a_folder_is_read_off_the_ui_thread_and_changes_are_picked_up() {
        let dir = tempdir("store-load");
        write_event(&dir, "a", "First", "20261202T090000", "20261202T100000");
        let mut store = Store::new(&egui::Context::default());
        store.add(dir.clone());
        store.settle();
        assert_eq!(store.items(0).len(), 1);
        // Nothing changed: a check reads nothing and keeps the generation.
        let generation = store.generation;
        store.check(true);
        store.settle();
        assert_eq!(store.generation, generation);
        // A file dropped by a sync tool: the next check reads the folder again.
        write_event(&dir, "b", "Second", "20261203T090000", "20261203T100000");
        store.check(true);
        store.settle();
        assert_eq!(store.items(0).len(), 2);
    }

    #[test]
    fn a_folder_that_vanished_reports_an_error_and_keeps_the_last_read() {
        let dir = tempdir("store-gone");
        write_event(&dir, "a", "First", "20261202T090000", "20261202T100000");
        let mut store = Store::new(&egui::Context::default());
        store.add(dir.clone());
        store.settle();
        std::fs::remove_dir_all(&dir).unwrap();
        store.send(Cmd::Load(dir));
        store.settle();
        assert!(store.slots[0].error.is_some());
        assert_eq!(store.items(0).len(), 1);
    }
}
