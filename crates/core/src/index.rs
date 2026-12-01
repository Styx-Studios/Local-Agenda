//! The local index: what was parsed from each file, kept outside the synced folders so a calendar
//! of thousands of items opens without reading them all again. It is only a cache: delete it, or
//! let a bad one be ignored, and the calendar is read from the files and the index rebuilt.

use std::collections::{HashMap, HashSet};
use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::{Error, Item, Result};

/// Version of the index layout; an index with another version is discarded.
const VERSION: u32 = 1;

/// What identifies one state of a file: size and modification time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    len: u64,
    secs: i64,
    nanos: u32,
}

impl Stamp {
    pub fn of(meta: &Metadata) -> Stamp {
        let since = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
        Stamp { len: meta.len(), secs: since.map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0)), nanos: since.map_or(0, |d| d.subsec_nanos()) }
    }
}

/// The result of reading one file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parsed {
    pub item: Option<Item>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Entry {
    stamp: Stamp,
    parsed: Parsed,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Index {
    version: u32,
    entries: HashMap<String, Entry>,
    #[serde(skip)]
    path: Option<PathBuf>,
    #[serde(skip)]
    dirty: bool,
}

impl Index {
    /// The index stored at `path`; a missing, unreadable or outdated file gives an empty index.
    pub fn open(path: &Path) -> Index {
        let loaded = std::fs::read(path).ok().and_then(|b| serde_json::from_slice::<Index>(&b).ok()).filter(|i| i.version == VERSION);
        let mut index = loaded.unwrap_or_default();
        index.version = VERSION;
        index.path = Some(path.to_path_buf());
        index
    }

    /// An index that is never saved (used when no cache folder is given).
    pub fn in_memory() -> Index {
        Index { version: VERSION, ..Index::default() }
    }

    pub(crate) fn get(&self, file: &str, stamp: Stamp) -> Option<&Parsed> {
        self.entries.get(file).filter(|e| e.stamp == stamp).map(|e| &e.parsed)
    }

    pub(crate) fn put(&mut self, file: &str, stamp: Stamp, parsed: Parsed) {
        self.entries.insert(file.to_string(), Entry { stamp, parsed });
        self.dirty = true;
    }

    /// Forget files that are gone.
    pub(crate) fn retain(&mut self, present: &HashSet<String>) {
        let before = self.entries.len();
        self.entries.retain(|k, _| present.contains(k));
        self.dirty |= self.entries.len() != before;
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Write the index if it changed and has a place to live.
    pub fn save(&mut self) -> Result<()> {
        let Some(path) = self.path.clone().filter(|_| self.dirty) else { return Ok(()) };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        }
        let bytes = serde_json::to_vec(self).map_err(|e| Error::Invalid(format!("index: {e}")))?;
        craft_atomic::atomic_write(&path, &bytes).map_err(|e| Error::io(&path, e))?;
        self.dirty = false;
        Ok(())
    }
}
