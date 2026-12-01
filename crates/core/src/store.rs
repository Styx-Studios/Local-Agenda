//! Changing a calendar folder: conservative writes, the trash, and settling conflicts.
//!
//! Rules: a file is replaced by writing a temporary file and renaming it; an item that did not
//! change is not rewritten; deleting moves the file to `.lixeira/` (it syncs with the calendar);
//! emptying the trash is the only way anything is really removed, and it is its own call.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::conflicts::Conflict;
use crate::names::{TRASH_DIR, file_name_for};
use crate::{Calendar, Error, Item, Result, When, convert, ics};

/// A file in the trash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trashed {
    pub file: String,
    pub item: Option<Item>,
}

impl Calendar {
    /// Create or update an item; returns what is on disk afterwards. Nothing is written when
    /// `item` is what the file already says.
    pub fn save(&self, item: &Item) -> Result<Item> {
        let now = When::now();
        let file = match item.file() {
            Some(f) => f.to_string(),
            None => self.free_name(item.uid())?,
        };
        let path = self.path_of(&file)?;
        let mut root = if path.exists() { self.read_doc(&file)?.0 } else { convert::new_document(item, &now) };
        let existed = path.exists();
        let changed = !existed || convert::apply_item(&mut root, item, &now);
        if changed {
            craft_atomic::atomic_write(&path, ics::to_string(&root).as_bytes()).map_err(|e| Error::io(&path, e))?;
        }
        let mut saved = convert::read_item(&root).ok_or_else(|| Error::Invalid(format!("{file}: the saved item cannot be read back")))?;
        saved.set_file(Some(file));
        Ok(saved)
    }

    /// A file name for a new item that no file in the folder uses.
    pub(crate) fn free_name(&self, uid: &str) -> Result<String> {
        let first = file_name_for(uid);
        let stem = first.trim_end_matches(".ics").to_string();
        let mut name = first;
        for n in 2..1000 {
            if !self.path_of(&name)?.exists() {
                return Ok(name);
            }
            name = format!("{stem}-{n}.ics");
        }
        Err(Error::Invalid(format!("no free file name for {uid}")))
    }

    fn trash_dir(&self) -> PathBuf {
        self.dir.join(TRASH_DIR)
    }

    /// Move an item's file to the trash; returns its name there.
    pub fn trash(&self, file: &str) -> Result<String> {
        let from = self.path_of(file)?;
        if !from.is_file() {
            return Err(Error::NotFound(format!("{file} is not in this calendar")));
        }
        let dir = self.trash_dir();
        std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        let (to, name) = unique_in(&dir, file);
        std::fs::rename(&from, &to).map_err(|e| Error::io(&from, e))?;
        Ok(name)
    }

    pub fn list_trash(&self) -> Result<Vec<Trashed>> {
        let dir = self.trash_dir();
        let Ok(rd) = std::fs::read_dir(&dir) else { return Ok(Vec::new()) };
        let mut out: Vec<Trashed> = rd
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.to_ascii_lowercase().ends_with(".ics") && !n.starts_with('.'))
            .map(|file| Trashed { item: read_item_at(&dir.join(&file)), file })
            .collect();
        out.sort_by(|a, b| a.file.cmp(&b.file));
        Ok(out)
    }

    /// Bring a file back from the trash (under a new name if the old one is taken).
    pub fn restore(&self, trashed: &str) -> Result<String> {
        let from = self.trash_dir().join(plain_name(trashed)?);
        if !from.is_file() {
            return Err(Error::NotFound(format!("{trashed} is not in the trash")));
        }
        let (to, name) = unique_in(&self.dir, trashed);
        std::fs::rename(&from, &to).map_err(|e| Error::io(&from, e))?;
        Ok(name)
    }

    /// Delete everything in the trash for good. Returns how many files went.
    pub fn empty_trash(&self) -> Result<usize> {
        let dir = self.trash_dir();
        let Ok(rd) = std::fs::read_dir(&dir) else { return Ok(0) };
        let mut n = 0;
        for e in rd.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file())) {
            std::fs::remove_file(e.path()).map_err(|er| Error::io(&e.path(), er))?;
            n += 1;
        }
        Ok(n)
    }

    /// Settle a conflict by keeping `keep` (one of its files) as the item. The original file
    /// takes `keep`'s content; everything else, including what the original held, goes to the trash.
    pub fn resolve_conflict(&self, conflict: &Conflict, keep: &str) -> Result<()> {
        let original = conflict.versions.first().ok_or_else(|| Error::Invalid("empty conflict".into()))?.file.clone();
        if !conflict.versions.iter().any(|v| v.file == keep) {
            return Err(Error::Invalid(format!("{keep} is not a version of this conflict")));
        }
        if keep != original {
            let kept = std::fs::read(self.path_of(keep)?).map_err(|e| Error::io(&self.dir.join(keep), e))?;
            let orig_path = self.path_of(&original)?;
            let dir = self.trash_dir();
            std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
            let (backup, _) = unique_in(&dir, &original);
            std::fs::copy(&orig_path, &backup).map_err(|e| Error::io(&orig_path, e))?;
            craft_atomic::atomic_write(&orig_path, &kept).map_err(|e| Error::io(&orig_path, e))?;
        }
        for v in conflict.versions.iter().filter(|v| v.file != original) {
            self.trash(&v.file)?;
        }
        Ok(())
    }
}

fn plain_name(name: &str) -> Result<&str> {
    if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
        return Err(Error::Invalid(format!("`{name}` is not a file name")));
    }
    Ok(name)
}

/// `dir/name`, or `dir/name-2` ... when taken.
fn unique_in(dir: &Path, name: &str) -> (PathBuf, String) {
    let stem = name.strip_suffix(".ics").unwrap_or(name);
    let mut candidate = name.to_string();
    let mut n = 2;
    while dir.join(&candidate).exists() {
        candidate = format!("{stem}-{n}.ics");
        n += 1;
    }
    (dir.join(&candidate), candidate)
}

fn read_item_at(path: &Path) -> Option<Item> {
    let bytes = std::fs::read(path).ok()?;
    let (top, _) = ics::parse(&String::from_utf8_lossy(&bytes));
    top.iter().find(|c| c.name == "VCALENDAR").and_then(convert::read_item)
}
