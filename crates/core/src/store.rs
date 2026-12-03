//! Changing a calendar folder: conservative writes, the trash, and settling conflicts.
//!
//! Rules: a file is replaced by writing a temporary file and renaming it; an item that did not
//! change is not rewritten; deleting moves the file to `.lixeira/` (it syncs with the calendar);
//! emptying the trash is the only way anything is really removed, and it is its own call. A
//! read-only calendar (or a subscription) refuses every one of these with [`Error::Refused`].

use std::io;

use serde::{Deserialize, Serialize};

use crate::conflicts::Conflict;
use crate::folder::item_name;
use crate::names::{TRASH_DIR, file_name_for};
use crate::{Calendar, Error, Item, Result, When, convert, ics};

const TRASH: Option<&str> = Some(TRASH_DIR);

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
        self.check_writable()?;
        let now = When::now();
        let file = match item.file() {
            Some(f) => f.to_string(),
            None => self.free_name(item.uid())?,
        };
        let name = item_name(&file)?;
        let existed = self.exists(None, name)?;
        let mut root = if existed { self.read_doc(&file)?.0 } else { convert::new_document(item, &now) };
        let changed = !existed || convert::apply_item(&mut root, item, &now);
        if changed {
            self.put(None, name, ics::to_string(&root).as_bytes())?;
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
            if !self.exists(None, item_name(&name)?)? {
                return Ok(name);
            }
            name = format!("{stem}-{n}.ics");
        }
        Err(Error::Invalid(format!("no free file name for {uid}")))
    }

    /// Whether `sub/name` is a file (not a folder, not missing).
    fn is_file(&self, sub: Option<&str>, name: &str) -> Result<bool> {
        Ok(self.dir.stat(sub, name).map_err(|e| self.err(sub, name, e))?.is_some_and(|e| !e.is_dir))
    }

    /// Move an item's file to the trash; returns its name there.
    pub fn trash(&self, file: &str) -> Result<String> {
        self.check_writable()?;
        let name = item_name(file)?;
        if !self.is_file(None, name)? {
            return Err(Error::NotFound(format!("{file} is not in this calendar")));
        }
        self.dir.create_dir(TRASH_DIR).map_err(|e| self.err(TRASH, "", e))?;
        let to = self.unique_in(TRASH, file)?;
        self.dir.rename(None, name, TRASH, &to).map_err(|e| self.err(None, name, e))?;
        Ok(to)
    }

    /// The plain files of the trash; a trash that does not exist yet is empty.
    fn trash_files(&self) -> Result<Vec<String>> {
        match self.dir.list(TRASH) {
            Ok(entries) => Ok(entries.into_iter().filter(|e| !e.is_dir).map(|e| e.name).collect()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(self.err(TRASH, "", e)),
        }
    }

    pub fn list_trash(&self) -> Result<Vec<Trashed>> {
        let mut out: Vec<Trashed> = self
            .trash_files()?
            .into_iter()
            .filter(|n| n.to_ascii_lowercase().ends_with(".ics") && !n.starts_with('.'))
            .map(|file| Trashed { item: self.read_item_in_trash(&file), file })
            .collect();
        out.sort_by(|a, b| a.file.cmp(&b.file));
        Ok(out)
    }

    /// Bring a file back from the trash (under a new name if the old one is taken).
    pub fn restore(&self, trashed: &str) -> Result<String> {
        self.check_writable()?;
        let from = plain_name(trashed)?;
        if !self.is_file(TRASH, from)? {
            return Err(Error::NotFound(format!("{trashed} is not in the trash")));
        }
        let to = self.unique_in(None, trashed)?;
        self.dir.rename(TRASH, from, None, &to).map_err(|e| self.err(TRASH, from, e))?;
        Ok(to)
    }

    /// Delete everything in the trash for good. Returns how many files went.
    pub fn empty_trash(&self) -> Result<usize> {
        self.check_writable()?;
        let files = self.trash_files()?;
        for name in &files {
            self.dir.remove(TRASH, name).map_err(|e| self.err(TRASH, name, e))?;
        }
        Ok(files.len())
    }

    /// Settle a conflict by keeping `keep` (one of its files) as the item. The original file
    /// takes `keep`'s content; everything else, including what the original held, goes to the trash.
    pub fn resolve_conflict(&self, conflict: &Conflict, keep: &str) -> Result<()> {
        self.check_writable()?;
        let original = conflict.versions.first().ok_or_else(|| Error::Invalid("empty conflict".into()))?.file.clone();
        if !conflict.versions.iter().any(|v| v.file == keep) {
            return Err(Error::Invalid(format!("{keep} is not a version of this conflict")));
        }
        if keep != original {
            let kept = self.get(None, item_name(keep)?)?;
            let orig = item_name(&original)?;
            self.dir.create_dir(TRASH_DIR).map_err(|e| self.err(TRASH, "", e))?;
            let backup = self.unique_in(TRASH, &original)?;
            self.dir.copy(None, orig, TRASH, &backup).map_err(|e| self.err(None, orig, e))?;
            self.put(None, orig, &kept)?;
        }
        for v in conflict.versions.iter().filter(|v| v.file != original) {
            self.trash(&v.file)?;
        }
        Ok(())
    }

    /// `name`, or `name-2` ... when `sub` (or the folder) already has a file by that name.
    fn unique_in(&self, sub: Option<&str>, name: &str) -> Result<String> {
        let stem = name.strip_suffix(".ics").unwrap_or(name);
        let mut candidate = name.to_string();
        let mut n = 2;
        while self.exists(sub, &candidate)? {
            candidate = format!("{stem}-{n}.ics");
            n += 1;
        }
        Ok(candidate)
    }

    fn read_item_in_trash(&self, file: &str) -> Option<Item> {
        let bytes = self.dir.read(TRASH, file).ok()?;
        let (top, _) = ics::parse(&String::from_utf8_lossy(&bytes));
        top.iter().find(|c| c.name == "VCALENDAR").and_then(convert::read_item)
    }
}

fn plain_name(name: &str) -> Result<&str> {
    if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
        return Err(Error::Invalid(format!("`{name}` is not a file name")));
    }
    Ok(name)
}
