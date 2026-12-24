//! The calendars the window shows: the list of folders, what was last read of each, and the
//! channel to the [`worker`](crate::worker) thread that does the reading and writing.

use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use localagenda_core::Item;

use crate::subscriptions::{self, Fetcher, Job};
use crate::tl;
use crate::worker::{self, BatchKind, Change, Cmd, Reply, Snapshot};

/// How often the folders are looked at for changes made by a sync tool.
pub const POLL_EVERY: Duration = Duration::from_secs(10);
/// How often the subscriptions are asked whether they are due.
const SUBSCRIPTIONS_EVERY: Duration = Duration::from_secs(60);
/// A change that has not moved for this long (a network folder that does not answer) holds an update no more; nor does a
/// delivery of reminders.
pub const STUCK_AFTER: Duration = Duration::from_secs(60);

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
    /// Commands sent whose `Finished` has not come back, in order: whether each one writes.
    pending: VecDeque<bool>,
    /// When the last change was sent, or the last command finished.
    moved: Instant,
    /// The calendar thread (`None`: it could not start).
    worker: Option<JoinHandle<()>>,
    /// Whether the person was told that the thread stopped.
    told_stopped: bool,
    /// Whether a change was lost with the thread.
    lost: bool,
    last_check: Instant,
    /// Bumped whenever a read replaced a snapshot: views cache what they derive from it.
    pub generation: u64,
    pub last_trashed: Option<Trashed>,
    pub last_applied: Option<Applied>,
    /// The latest failure of a change, for the status line.
    pub failure: Option<String>,
    /// The thread that refreshes subscriptions (network only for those).
    subs: Sender<Job>,
    last_subs_check: Option<Instant>,
    /// Subscriptions never refreshed that were already handed to the thread this session.
    kicked: HashSet<PathBuf>,
    /// Folders the worker just made subscriptions of, for the window to list.
    pub subscribed: Vec<PathBuf>,
}

/// What downloads the subscriptions.
#[cfg(not(test))]
fn fetcher() -> Fetcher {
    Arc::new(crate::fetch::fetch)
}

/// Tests never reach the network: a test that needs a feed gives its own fetcher.
#[cfg(test)]
fn fetcher() -> Fetcher {
    Arc::new(|_: &str| Err("no network in tests".to_string()))
}

impl Store {
    pub fn new(ctx: &egui::Context) -> Store {
        Store::with_fetcher(ctx, fetcher())
    }

    /// A store whose subscriptions download through `fetch` (tests give a fixture).
    pub fn with_fetcher(ctx: &egui::Context, fetch: Fetcher) -> Store {
        let (cmd_tx, cmd_rx) = channel();
        let (reply_tx, reply_rx) = channel();
        let subs_ctx = ctx.clone();
        let subs = subscriptions::start(fetch, reply_tx.clone(), move || subs_ctx.request_repaint());
        let ctx = ctx.clone();
        let spawned =
            std::thread::Builder::new().name("calendar-io".into()).spawn(move || worker::run(cmd_rx, reply_tx, move || ctx.request_repaint()));
        let worker = spawned.inspect_err(|e| log::error!("cannot start the calendar thread: {e}")).ok();
        Store {
            slots: Vec::new(),
            tx: cmd_tx,
            rx: reply_rx,
            pending: VecDeque::new(),
            moved: Instant::now(),
            worker,
            told_stopped: false,
            lost: false,
            last_check: Instant::now(),
            generation: 0,
            last_trashed: None,
            last_applied: None,
            failure: None,
            subs,
            last_subs_check: None,
            kicked: HashSet::new(),
            subscribed: Vec::new(),
        }
    }

    /// Fetch a subscription now, due or not; a failure shows on the status line.
    pub fn refresh_now(&mut self, path: &Path) {
        if self.subs.send(Job { paths: vec![path.to_path_buf()], force: true }).is_err() {
            self.failure = Some(tl!("the subscriptions thread stopped").into());
        }
    }

    /// A subscription that was never refreshed (just made, or just listed) goes to the thread at once.
    fn kick_new_subscription(&mut self, path: &Path, snapshot: &Snapshot) {
        let never = snapshot.info.subscription.is_some() && snapshot.status.as_ref().is_some_and(|s| s.last_attempt.is_none());
        if never && self.kicked.insert(path.to_path_buf()) {
            let _ = self.subs.send(Job { paths: vec![path.to_path_buf()], force: false });
        }
    }

    pub fn send(&mut self, cmd: Cmd) {
        if let Cmd::Load(path) = &cmd
            && let Some(slot) = self.slot_mut(path)
        {
            slot.loading = true;
        }
        let writes = cmd.writes();
        if self.tx.send(cmd).is_ok() {
            self.pending.push_back(writes);
            if writes {
                self.moved = Instant::now();
            }
        } else {
            self.stopped(writes);
        }
    }

    /// The calendar thread broke down: nothing waits for it any more. Said once, and again for each change `lost`
    /// (the folders are looked at every few seconds, and a notice put away must stay away).
    fn stopped(&mut self, lost: bool) {
        self.slots.iter_mut().for_each(|s| s.loading = false);
        self.lost |= lost;
        if lost || !self.told_stopped {
            log::error!("the calendar thread stopped{}", if lost { ", and a change was lost" } else { "" });
            self.failure = Some(tl!("the calendar thread stopped").into());
        }
        self.told_stopped = true;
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
        !self.pending.is_empty()
    }

    /// Whether a change is on its way to a folder. One that is stuck does not count: it may never end.
    pub fn writing(&self) -> bool {
        self.pending.contains(&true) && self.moved.elapsed() < STUCK_AFTER
    }

    /// Waits until the calendar thread is done with every change sent so far, at most `limit`. False when one is still
    /// on its way, or was lost with the thread (now or before). One that a folder refused is done, and is in
    /// [`Self::failure`].
    pub fn finish_writes(&mut self, limit: Duration) -> bool {
        let start = Instant::now();
        loop {
            self.poll();
            if !self.pending.contains(&true) {
                return !self.lost;
            }
            if start.elapsed() >= limit {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The items of the calendar at `index` (empty until it is read).
    pub fn items(&self, index: usize) -> &[Item] {
        self.slots.get(index).and_then(|s| s.snapshot.as_ref()).map_or(&[], |s| &s.loaded.items)
    }

    /// Takes the replies that came in. Call it every frame.
    pub fn poll(&mut self) {
        // Asked before the replies are read: a thread that ended sends no more.
        let stopped = self.worker.as_ref().is_none_or(JoinHandle::is_finished);
        while let Ok(reply) = self.rx.try_recv() {
            match reply {
                Reply::Loaded(path, result) => {
                    self.generation += 1;
                    if let Ok(snapshot) = &result {
                        self.kick_new_subscription(&path, snapshot);
                    }
                    if let Some(slot) = self.slot_mut(&path) {
                        slot.loading = false;
                        match result {
                            Ok(snapshot) => (slot.snapshot, slot.error) = (Some(*snapshot), None),
                            Err(message) => slot.error = Some(message),
                        }
                    }
                }
                Reply::Failed(message) => {
                    log::warn!("a change was not made: {message}");
                    self.failure = Some(message);
                }
                Reply::Subscribed(path) => self.subscribed.push(path),
                Reply::Trashed { path, trashed, title } => self.last_trashed = Some(Trashed { path, trashed, title }),
                Reply::Applied { undo, done, kind } => self.last_applied = Some(Applied { undo, done, kind }),
                Reply::Finished => {
                    self.pending.pop_front();
                    self.moved = Instant::now();
                }
            }
        }
        if stopped && self.busy() {
            // What it had to do will not be done.
            self.stopped(self.pending.contains(&true));
            self.pending.clear();
        }
    }

    /// Asks the worker to re-read the folders that changed; at most once per [`POLL_EVERY`]
    /// unless `force` (the window just got focus).
    pub fn check(&mut self, force: bool) {
        if self.last_subs_check.is_none_or(|t| t.elapsed() >= SUBSCRIPTIONS_EVERY) && !self.slots.is_empty() {
            self.last_subs_check = Some(Instant::now());
            let paths = self.slots.iter().filter(|s| s.snapshot.as_ref().is_some_and(|x| x.info.subscription.is_some())).map(|s| s.path.clone());
            let paths: Vec<PathBuf> = paths.collect();
            if !paths.is_empty() {
                let _ = self.subs.send(Job { paths, force: false });
            }
        }
        if !force && self.last_check.elapsed() < POLL_EVERY {
            return;
        }
        self.last_check = Instant::now();
        if !self.busy() && !self.slots.is_empty() {
            let paths = self.slots.iter().map(|s| s.path.clone()).collect();
            self.send(Cmd::Check(paths));
        }
    }

    /// A change that never ends (a folder that does not answer).
    #[cfg(test)]
    pub fn stuck(&mut self) {
        self.pending.push_back(true);
        self.moved = Instant::now();
    }

    /// The calendar thread broke down.
    #[cfg(test)]
    pub fn break_down(&mut self) {
        self.tx = channel().0;
        let ended = std::thread::spawn(|| {});
        while !ended.is_finished() {
            std::thread::yield_now();
        }
        self.worker = Some(ended);
    }

    /// Waits until every command sent so far was answered (tests, and the start-up of the
    /// kittest smoke).
    #[cfg(test)]
    pub fn settle(&mut self) {
        let end = Instant::now() + Duration::from_secs(20);
        while self.busy() && Instant::now() < end {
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

    /// A "writing" that never ends would hold an update for ever, and the re-read of the folders with it.
    #[test]
    fn a_change_that_will_never_be_written_holds_nothing_for_ever() {
        let mut store = Store::new(&egui::Context::default());
        store.stuck();
        assert!(store.writing());
        store.moved = Instant::now().checked_sub(STUCK_AFTER).unwrap();
        assert!(!store.writing() && store.busy(), "stuck, not done");
        assert!(!store.finish_writes(Duration::from_millis(20)), "and an exit does not wait for ever");

        store.moved = Instant::now();
        store.break_down();
        assert!(store.writing());
        store.poll();
        assert!(!store.busy() && !store.writing());
        assert_eq!(store.failure.as_deref(), Some("the calendar thread stopped"), "the change was lost: it is said");
        assert!(!store.finish_writes(Duration::ZERO), "nor does it count as written");
    }

    /// The folders are looked at every few seconds: a notice put away does not come back with each look. A change that
    /// is lost is said every time.
    #[test]
    fn a_thread_that_stopped_is_said_once_and_again_for_each_change() {
        let dir = tempdir("store-stopped");
        let mut store = Store::new(&egui::Context::default());
        store.break_down();
        store.add(dir.clone());
        assert!(!store.slots[0].loading, "nobody is reading it");
        assert!(store.failure.take().is_some());
        for _ in 0..3 {
            store.check(true);
            store.poll();
        }
        assert_eq!(store.failure, None, "said again");
        assert!(store.finish_writes(Duration::ZERO), "no change was lost");
        store.send(Cmd::EmptyTrash(dir));
        assert!(store.failure.is_some(), "a change was lost in silence");
        assert!(!store.finish_writes(Duration::ZERO), "and it counts as written");
    }

    #[test]
    fn a_thread_that_stopped_is_said_in_the_language_of_the_window() {
        crate::i18n::set_language("pt-br");
        let mut store = Store::new(&egui::Context::default());
        store.break_down();
        store.add(tempdir("store-stopped-pt"));
        store.subs = channel().0;
        let calendars = store.failure.take();
        store.refresh_now(Path::new("x"));
        let subscriptions = store.failure.take();
        crate::i18n::set_language("en");
        assert_eq!(calendars.as_deref(), Some("a thread dos calendários parou"));
        assert_eq!(subscriptions.as_deref(), Some("a thread das assinaturas parou"));
    }
}
