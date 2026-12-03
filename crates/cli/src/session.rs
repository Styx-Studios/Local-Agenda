//! The calendars one run of the tool works with, which of them may be written, and the settings
//! the commands share (time zone, origin mark, cache folder).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use localagenda_core::{Calendar, Index, Item, Loaded, Zone};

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
    pub fn load(&self, e: &Entry) -> Result<Loaded, String> {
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

    /// The calendars a question covers: the named one, or all.
    pub fn select(&self, name: Option<&str>) -> Result<Vec<&Entry>, String> {
        match name.filter(|n| !n.is_empty()) {
            Some(n) => Ok(vec![self.by_name(n)?]),
            None => Ok(self.entries.iter().collect()),
        }
    }

    fn by_name(&self, name: &str) -> Result<&Entry, String> {
        let lower = name.to_lowercase();
        let folder = |e: &Entry| e.cal.dir().file_name().map(|n| n.to_string_lossy().to_lowercase());
        let found = self
            .entries
            .iter()
            .find(|e| e.cal.info().id == name)
            .or_else(|| self.entries.iter().find(|e| e.cal.info().name.to_lowercase() == lower || folder(e).as_deref() == Some(lower.as_str())));
        found.ok_or_else(|| format!("no calendar `{name}`; list_calendars shows the ones available"))
    }

    /// The calendar to write to: the named one, or the only one there is. Refuses read-only ones.
    pub fn writable(&self, name: Option<&str>) -> Result<&Entry, String> {
        let entry = match name.filter(|n| !n.is_empty()) {
            Some(n) => self.by_name(n)?,
            None => match self.entries.as_slice() {
                [only] => only,
                _ => return Err("several calendars are open: name one in `calendar`".into()),
            },
        };
        self.check_writable(entry)?;
        Ok(entry)
    }

    pub fn check_writable(&self, e: &Entry) -> Result<(), String> {
        let info = e.cal.info();
        if info.subscription.is_some() {
            Err(format!("calendar `{}` is a subscription (read-only): it changes only when the app refreshes it from its link", info.name))
        } else if info.read_only {
            Err(format!("calendar `{}` is read-only (marked in its calendar.json); nothing in it can be changed", info.name))
        } else if !e.writable {
            Err(format!("calendar `{}` is read-only for this server (it was not listed with --write)", info.name))
        } else {
            Ok(())
        }
    }

    /// Find an item by `UID` in the named calendar or in all of them.
    pub fn find(&self, uid: &str, name: Option<&str>) -> Result<(&Entry, Item), String> {
        let mut hits = Vec::new();
        for e in self.select(name)? {
            hits.extend(self.load(e)?.items.into_iter().filter(|i| i.uid() == uid).map(|i| (e, i)));
        }
        match hits.len() {
            0 => Err(format!("no item with id `{uid}`")),
            1 => hits.into_iter().next().ok_or_else(|| "no item".to_string()),
            _ => Err(format!("id `{uid}` exists in several calendars: name one in `calendar`")),
        }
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
