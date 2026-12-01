//! A calendar is a folder (vdir): one `.ics` per item and a `calendar.json`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::conflicts::{Conflict, group};
use crate::index::{Index, Parsed, Stamp};
use crate::names::{Kind, META_FILE, classify};
use crate::{CalendarInfo, Error, Item, Result, convert, ics, ids};

/// A problem with one file that did not stop the calendar from loading.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Warning {
    pub file: String,
    pub message: String,
}

/// Everything read from a calendar folder.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loaded {
    pub items: Vec<Item>,
    pub conflicts: Vec<Conflict>,
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Clone)]
pub struct Calendar {
    pub(crate) dir: PathBuf,
    pub(crate) info: CalendarInfo,
}

impl Calendar {
    /// Open an existing folder. A missing or broken `calendar.json` is not an error: the folder
    /// name stands in (nothing is written until the calendar itself is changed).
    pub fn open(dir: &Path) -> Result<Calendar> {
        if !dir.is_dir() {
            return Err(Error::NotFound(format!("{} is not a folder", dir.display())));
        }
        let from_json = std::fs::read(dir.join(META_FILE)).ok().and_then(|b| serde_json::from_slice::<CalendarInfo>(&b).ok());
        let info = from_json.unwrap_or_else(|| {
            let name = dir.file_name().map_or_else(|| "Calendar".to_string(), |n| n.to_string_lossy().into_owned());
            CalendarInfo { id: format!("folder-{}", slug(&name)), name, color: None }
        });
        Ok(Calendar { dir: dir.to_path_buf(), info })
    }

    /// Make `dir` a calendar: create the folder if needed and write `calendar.json`.
    pub fn create(dir: &Path, name: &str, color: Option<&str>) -> Result<Calendar> {
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        let info = CalendarInfo { id: ids::new_id(), name: name.trim().to_string(), color: color.map(str::to_string) };
        let cal = Calendar { dir: dir.to_path_buf(), info };
        cal.save_info()?;
        Ok(cal)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn info(&self) -> &CalendarInfo {
        &self.info
    }

    /// Rename or recolor the calendar (rewrites `calendar.json`).
    pub fn set_info(&mut self, name: &str, color: Option<&str>) -> Result<()> {
        self.info.name = name.trim().to_string();
        self.info.color = color.map(str::to_string);
        self.save_info()
    }

    fn save_info(&self) -> Result<()> {
        let path = self.dir.join(META_FILE);
        let bytes = serde_json::to_vec_pretty(&self.info).map_err(|e| Error::Invalid(e.to_string()))?;
        craft_atomic::atomic_write(&path, &bytes).map_err(|e| Error::io(&path, e))
    }

    /// The path of an item file; refuses names that could leave the folder.
    pub fn path_of(&self, file: &str) -> Result<PathBuf> {
        let plain = !file.is_empty() && !file.contains(['/', '\\']) && file != "." && file != ".." && classify(file) == Kind::Item;
        if plain { Ok(self.dir.join(file)) } else { Err(Error::Invalid(format!("`{file}` is not an item file name"))) }
    }

    /// Read and parse one item file (with its whole tree, for patching).
    pub(crate) fn read_doc(&self, file: &str) -> Result<(ics::Component, Item)> {
        let path = self.path_of(file)?;
        let bytes = std::fs::read(&path).map_err(|e| Error::io(&path, e))?;
        let (mut top, _) = ics::parse(&String::from_utf8_lossy(&bytes));
        let root = top.drain(..).find(|c| c.name == "VCALENDAR");
        let item = root.as_ref().and_then(convert::read_item).map(|mut i| {
            i.set_file(Some(file.to_string()));
            i
        });
        match (root, item) {
            (Some(root), Some(item)) => Ok((root, item)),
            _ => Err(Error::Invalid(format!("{file} holds no event or task"))),
        }
    }

    /// Read the whole folder. Broken files become warnings, foreign files are skipped, conflict
    /// copies are reported next to their original. `index` (a cache) makes a second read cheap.
    pub fn load(&self, mut index: Option<&mut Index>) -> Result<Loaded> {
        let rd = std::fs::read_dir(&self.dir).map_err(|e| Error::io(&self.dir, e))?;
        let mut files: Vec<(String, Stamp)> = Vec::new();
        for entry in rd.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            let name = entry.file_name().to_string_lossy().into_owned();
            if meta.is_file() && classify(&name) == Kind::Item {
                files.push((name, Stamp::of(&meta)));
            }
        }
        files.sort_by(|a, b| a.0.cmp(&b.0));
        let names: HashSet<String> = files.iter().map(|(n, _)| n.clone()).collect();
        let (mut items, mut warnings) = (Vec::new(), Vec::new());
        for (name, stamp) in &files {
            let cached = index.as_deref().and_then(|i| i.get(name, *stamp)).cloned();
            let parsed = match cached {
                Some(p) => p,
                None => {
                    let p = self.parse_file(name);
                    if let Some(i) = index.as_deref_mut() {
                        i.put(name, *stamp, p.clone());
                    }
                    p
                }
            };
            warnings.extend(parsed.warnings.into_iter().map(|message| Warning { file: name.clone(), message }));
            items.extend(parsed.item);
        }
        if let Some(i) = index.as_deref_mut() {
            i.retain(&names);
        }
        let (items, conflicts) = group(items, &names);
        Ok(Loaded { items, conflicts, warnings })
    }

    fn parse_file(&self, name: &str) -> Parsed {
        let path = self.dir.join(name);
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) => return Parsed { item: None, warnings: vec![format!("cannot read: {e}")] },
        };
        let (top, mut warnings) = ics::parse(&String::from_utf8_lossy(&bytes));
        let item = top.iter().find(|c| c.name == "VCALENDAR").and_then(convert::read_item).map(|mut i| {
            i.set_file(Some(name.to_string()));
            i
        });
        if item.is_none() {
            warnings.push("no event or task with a UID and a start was found; the file is left untouched".to_string());
        }
        Parsed { item, warnings }
    }
}

/// A folder name as an id fragment.
fn slug(name: &str) -> String {
    name.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect::<String>().trim_matches('-').to_string()
}
