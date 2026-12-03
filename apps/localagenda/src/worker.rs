//! The thread that touches calendar folders. The UI never reads or writes a calendar itself (a
//! folder on a sync client or a network share can stall): it sends a [`Cmd`] and draws what the
//! next [`Reply`] brings. Every change is followed by a fresh read of that calendar.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};

use localagenda_core::{Calendar, CalendarInfo, Conflict, Index, Item, Loaded, SubscriptionStatus, Trashed};

/// Everything the views need of one calendar.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub info: CalendarInfo,
    pub loaded: Loaded,
    pub trash: Vec<Trashed>,
    /// For a subscription: when it was last refreshed, and why the last try failed.
    pub status: Option<SubscriptionStatus>,
}

#[derive(Debug)]
pub enum Cmd {
    /// Read the calendar now.
    Load(PathBuf),
    /// Read the calendars whose folder changed since they were last read.
    Check(Vec<PathBuf>),
    Save {
        path: PathBuf,
        item: Box<Item>,
    },
    Trash {
        path: PathBuf,
        file: String,
        title: String,
    },
    Restore {
        path: PathBuf,
        file: String,
    },
    EmptyTrash(PathBuf),
    Resolve {
        path: PathBuf,
        conflict: Box<Conflict>,
        keep: String,
    },
    SetInfo {
        path: PathBuf,
        name: String,
        color: Option<String>,
    },
    /// Make a folder a calendar (creating it when needed).
    Create {
        path: PathBuf,
        name: String,
        color: Option<String>,
    },
    /// Mark a calendar read-only, or writable again.
    SetReadOnly {
        path: PathBuf,
        read_only: bool,
    },
    /// Make an empty folder a calendar subscribed to `url` (its items come with the first refresh).
    Subscribe {
        path: PathBuf,
        name: String,
        color: Option<String>,
        url: String,
        refresh_minutes: u32,
    },
}

#[derive(Debug)]
pub enum Reply {
    Loaded(PathBuf, Result<Box<Snapshot>, String>),
    /// A change failed; the text is the core's own English message.
    Failed(String),
    /// An item went to the trash as `trashed` (so "Undo" can bring it back).
    Trashed {
        path: PathBuf,
        trashed: String,
        title: String,
    },
    /// A subscription was made in this folder: the window lists it.
    Subscribed(PathBuf),
    /// A command finished: the UI counts these to know when it is idle.
    Finished,
}

/// The folder of the local index (a cache outside the synced folders, shared with the command-line
/// tool): `%LOCALAPPDATA%/LocalAgenda/cache` on Windows, else `$XDG_CACHE_HOME/localagenda` or
/// `~/.cache/localagenda`. Tests use none, so they never touch the real one.
fn cache_dir() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        return env("LOCALAPPDATA").map(|d| d.join("LocalAgenda").join("cache"));
    }
    env("XDG_CACHE_HOME").or_else(|| env("HOME").map(|h| h.join(".cache"))).map(|d| d.join("localagenda"))
}

/// Reads one calendar folder, through the index when there is a cache folder.
pub fn read(path: &Path) -> Result<Box<Snapshot>, String> {
    let cal = Calendar::open(path).map_err(|e| e.to_string())?;
    let loaded = match cache_dir() {
        None => cal.load(None),
        Some(dir) => {
            let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
            let mut hasher = DefaultHasher::new();
            canonical.hash(&mut hasher);
            let mut index = Index::open(&dir.join(format!("{:016x}.json", hasher.finish())));
            let loaded = cal.load(Some(&mut index));
            if let Err(e) = index.save() {
                log::debug!("index not saved: {e}");
            }
            loaded
        }
    }
    .map_err(|e| e.to_string())?;
    let trash = cal.list_trash().unwrap_or_default();
    let status = cal.info().subscription.as_ref().map(|_| cal.subscription_status());
    Ok(Box::new(Snapshot { info: cal.info().clone(), loaded, trash, status }))
}

/// A cheap fingerprint of a folder: the names, sizes and modification times of its files and of
/// its trash. A sync client touching any of them changes it.
pub fn fingerprint(path: &Path) -> u64 {
    let mut hasher = DefaultHasher::new();
    for dir in [path.to_path_buf(), path.join(localagenda_core::names::TRASH_DIR)] {
        let mut rows: Vec<(String, u64, Option<std::time::SystemTime>)> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.metadata().ok().map(|m| (e.file_name().to_string_lossy().into_owned(), m.len(), m.modified().ok())))
            .collect();
        rows.sort();
        rows.hash(&mut hasher);
    }
    hasher.finish()
}

/// Runs commands until the sender is dropped. `wake` asks the UI to draw the replies.
pub fn run(rx: Receiver<Cmd>, tx: Sender<Reply>, wake: impl Fn()) {
    let mut seen: HashMap<PathBuf, u64> = HashMap::new();
    for cmd in rx {
        let mut out = Vec::new();
        handle(cmd, &mut seen, &mut out);
        out.push(Reply::Finished);
        for reply in out {
            if tx.send(reply).is_err() {
                return;
            }
        }
        wake();
    }
}

fn handle(cmd: Cmd, seen: &mut HashMap<PathBuf, u64>, out: &mut Vec<Reply>) {
    match cmd {
        Cmd::Load(path) => load(seen, path, out),
        Cmd::Check(paths) => {
            for path in paths {
                if seen.get(&path) != Some(&fingerprint(&path)) {
                    load(seen, path, out);
                }
            }
        }
        Cmd::Save { path, item } => {
            let result = Calendar::open(&path).and_then(|c| c.save(&item)).map(|_| ()).map_err(|e| e.to_string());
            change(seen, path, out, result);
        }
        Cmd::Trash { path, file, title } => {
            match Calendar::open(&path).and_then(|c| c.trash(&file)) {
                Ok(trashed) => out.push(Reply::Trashed { path: path.clone(), trashed, title }),
                Err(e) => out.push(Reply::Failed(e.to_string())),
            }
            change(seen, path, out, Ok(()));
        }
        Cmd::Restore { path, file } => {
            let result = Calendar::open(&path).and_then(|c| c.restore(&file)).map(|_| ()).map_err(|e| e.to_string());
            change(seen, path, out, result);
        }
        Cmd::EmptyTrash(path) => {
            let result = Calendar::open(&path).and_then(|c| c.empty_trash()).map(|_| ()).map_err(|e| e.to_string());
            change(seen, path, out, result);
        }
        Cmd::Resolve { path, conflict, keep } => {
            let result = Calendar::open(&path).and_then(|c| c.resolve_conflict(&conflict, &keep)).map_err(|e| e.to_string());
            change(seen, path, out, result);
        }
        Cmd::SetInfo { path, name, color } => {
            let result = Calendar::open(&path).and_then(|mut c| c.set_info(&name, color.as_deref())).map_err(|e| e.to_string());
            change(seen, path, out, result);
        }
        Cmd::Create { path, name, color } => {
            let result = Calendar::create(&path, &name, color.as_deref()).map(|_| ()).map_err(|e| e.to_string());
            change(seen, path, out, result);
        }
        Cmd::SetReadOnly { path, read_only } => {
            let result = Calendar::open(&path).and_then(|mut c| c.set_read_only(read_only)).map_err(|e| e.to_string());
            change(seen, path, out, result);
        }
        Cmd::Subscribe { path, name, color, url, refresh_minutes } => {
            match Calendar::create_subscription(&path, &name, color.as_deref(), &url, refresh_minutes) {
                Ok(_) => out.push(Reply::Subscribed(path)),
                Err(e) => out.push(Reply::Failed(e.to_string())),
            }
        }
    }
}

fn load(seen: &mut HashMap<PathBuf, u64>, path: PathBuf, out: &mut Vec<Reply>) {
    seen.insert(path.clone(), fingerprint(&path));
    out.push(Reply::Loaded(path.clone(), read(&path)));
}

/// Reports a failed change, then reads the calendar again whatever happened.
fn change(seen: &mut HashMap<PathBuf, u64>, path: PathBuf, out: &mut Vec<Reply>, result: Result<(), String>) {
    if let Err(message) = result {
        out.push(Reply::Failed(message));
    }
    load(seen, path, out);
}
