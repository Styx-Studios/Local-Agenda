//! The calendars one run of the tool works with, which of them may be written, and the settings
//! the commands share (time zone, origin mark, cache folder).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use localagenda_core::{Calendar, Index, Item, Loaded, Zone};
use localagenda_ops::{Agenda, CalMeta};

pub struct Entry {
    pub cal: Calendar,
    /// Listed for writing (no `--write` list, or in it). A read-only calendar still refuses: see [`Entry::can_write`].
    pub writable: bool,
    canonical: PathBuf,
}

impl Entry {
    /// Whether changes to this calendar's items are allowed: listed for writing, and not marked
    /// read-only nor a subscription in its `calendar.json`.
    pub fn can_write(&self) -> bool {
        self.writable && !self.cal.info().read_only && self.cal.info().subscription.is_none()
    }
}

pub struct Session {
    pub entries: Vec<Entry>,
    pub zone: Zone,
    /// The mark written to `X-LOCALAGENDA-ORIGEM` by changes made through this session (the MCP
    /// server always has one; a person using the CLI has none unless they pass `--origin`).
    pub origin: Option<String>,
    pub cache: Option<PathBuf>,
}

impl Session {
    /// `read` are calendars to open; `write`, when not empty, limits which of them may be changed
    /// (a `write` folder that is not in `read` is opened too).
    pub fn new(read: &[PathBuf], write: &[PathBuf], origin: Option<&str>, cache: Option<PathBuf>) -> Result<Session, String> {
        let mut entries: Vec<Entry> = Vec::new();
        for dir in read.iter().chain(write.iter()) {
            let canonical = std::fs::canonicalize(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            if entries.iter().any(|e| e.canonical == canonical) {
                continue;
            }
            let cal = Calendar::open(dir).map_err(|e| e.to_string())?;
            entries.push(Entry { cal, writable: false, canonical });
        }
        for e in &mut entries {
            e.writable = write.is_empty() || write.iter().any(|w| std::fs::canonicalize(w).is_ok_and(|c| c == e.canonical));
        }
        Ok(Session { entries, zone: Zone::from_env(), origin: origin.map(str::to_string), cache })
    }

    /// Read a calendar through its index when a cache folder is set.
    pub fn load_entry(&self, e: &Entry) -> Result<Loaded, String> {
        let Some(dir) = &self.cache else { return e.cal.load(None).map_err(|x| x.to_string()) };
        let mut hasher = DefaultHasher::new();
        e.canonical.hash(&mut hasher);
        let mut index = Index::open(&dir.join(format!("{:016x}.json", hasher.finish())));
        let loaded = e.cal.load(Some(&mut index)).map_err(|x| x.to_string())?;
        // A cache that cannot be written is not worth failing the read for; say so on stderr.
        if let Err(err) = index.save() {
            eprintln!("localagenda: cache not saved ({}): {err}", dir.display());
        }
        Ok(loaded)
    }

    /// The calendar to write to: the named one, or the only one there is. Refuses read-only ones.
    pub fn writable(&self, name: Option<&str>) -> Result<&Entry, String> {
        let cal = localagenda_ops::writable(self, name)?;
        self.entries.get(cal).ok_or_else(|| "no such calendar".to_string())
    }

    fn entry(&self, cal: usize) -> Result<&Entry, String> {
        self.entries.get(cal).ok_or_else(|| "no such calendar".to_string())
    }
}

/// The session writes at once: the CLI and the MCP server have no one to show a change to first.
impl Agenda for Session {
    fn zone(&self) -> Zone {
        self.zone
    }

    fn origin(&self) -> Option<&str> {
        self.origin.as_deref()
    }

    fn calendars(&self) -> Vec<CalMeta> {
        self.entries
            .iter()
            .map(|e| CalMeta {
                id: e.cal.info().id.clone(),
                name: e.cal.info().name.clone(),
                color: e.cal.info().color.clone(),
                folder: e.cal.dir().display().to_string(),
                folder_name: e.cal.dir().file_name().map(|n| n.to_string_lossy().into_owned()),
                writable: e.writable,
                read_only: e.cal.info().read_only,
                subscription: e.cal.info().subscription.as_ref().map(|s| s.url.clone()),
            })
            .collect()
    }

    fn load(&self, cal: usize) -> Result<Loaded, String> {
        self.load_entry(self.entry(cal)?)
    }

    fn save(&self, cal: usize, item: &Item) -> Result<Item, String> {
        self.entry(cal)?.cal.save(item).map_err(|x| x.to_string())
    }

    fn trash(&self, cal: usize, file: &str) -> Result<String, String> {
        self.entry(cal)?.cal.trash(file).map_err(|x| x.to_string())
    }

    fn read_only_reason(&self) -> &str {
        " for this server (it was not listed with --write)"
    }
}

/// The default cache folder: `%LOCALAPPDATA%\LocalAgenda\cache` on Windows, else
/// `$XDG_CACHE_HOME/localagenda` or `~/.cache/localagenda`. `None` when the system gives none.
pub fn default_cache() -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        return env("LOCALAPPDATA").map(|d| d.join("LocalAgenda").join("cache"));
    }
    env("XDG_CACHE_HOME").or_else(|| env("HOME").map(|h| h.join(".cache"))).map(|d| d.join("localagenda"))
}

pub fn path(p: &str) -> PathBuf {
    Path::new(p).to_path_buf()
}
