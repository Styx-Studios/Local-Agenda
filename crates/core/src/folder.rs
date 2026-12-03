//! A calendar is a folder (vdir): one `.ics` per item and a `calendar.json`.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::conflicts::{Conflict, group};
use crate::dir::{Dir, FsDir};
use crate::index::{Index, Parsed, Stamp};
use crate::names::{Kind, META_FILE, classify};
use crate::{CalendarInfo, Error, Item, Result, convert, ics, ids};

/// `calendar.json` as read: every field may be missing.
#[derive(Debug, Default, Deserialize)]
struct PartialInfo {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    color: Option<String>,
}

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
    pub(crate) dir: Arc<dyn Dir>,
    /// What the folder is called in messages: the path for a disk folder, any name otherwise.
    pub(crate) label: String,
    pub(crate) info: CalendarInfo,
}

impl Calendar {
    /// Open an existing folder on disk. A missing or broken `calendar.json` is not an error: the
    /// folder name stands in (nothing is written until the calendar itself is changed).
    pub fn open(dir: &Path) -> Result<Calendar> {
        Calendar::open_in(Arc::new(FsDir::open(dir)?), &dir.display().to_string())
    }

    /// Open a calendar folder reached through any [`Dir`]; `label` names it in messages.
    pub fn open_in(dir: Arc<dyn Dir>, label: &str) -> Result<Calendar> {
        // Another program may write a partial `calendar.json` (a name, no id): what it lacks comes
        // from the folder name.
        let meta = dir.read(None, META_FILE).ok().and_then(|b| serde_json::from_slice::<PartialInfo>(&b).ok()).unwrap_or_default();
        let folder = Path::new(label).file_name().map_or_else(|| "Calendar".to_string(), |n| n.to_string_lossy().into_owned());
        let name = meta.name.filter(|n| !n.trim().is_empty()).unwrap_or(folder);
        let id = meta.id.filter(|i| !i.trim().is_empty()).unwrap_or_else(|| format!("folder-{}", slug(&name)));
        let info = CalendarInfo { id, name, color: meta.color };
        Ok(Calendar { dir, label: label.to_string(), info })
    }

    /// Make a disk folder a calendar: create it if needed and write `calendar.json`.
    pub fn create(dir: &Path, name: &str, color: Option<&str>) -> Result<Calendar> {
        Calendar::create_in(Arc::new(FsDir::create(dir)?), &dir.display().to_string(), name, color)
    }

    /// Make the folder behind `dir` a calendar by writing `calendar.json`.
    pub fn create_in(dir: Arc<dyn Dir>, label: &str, name: &str, color: Option<&str>) -> Result<Calendar> {
        let info = CalendarInfo { id: ids::new_id(), name: name.trim().to_string(), color: color.map(str::to_string) };
        let cal = Calendar { dir, label: label.to_string(), info };
        cal.save_info()?;
        Ok(cal)
    }

    /// The folder's label as a path: the real path for a disk folder, only a display name otherwise.
    pub fn dir(&self) -> &Path {
        Path::new(&self.label)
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
        let bytes = serde_json::to_vec_pretty(&self.info).map_err(|e| Error::Invalid(e.to_string()))?;
        self.put(None, META_FILE, &bytes)
    }

    /// The path of an item file (for messages; a disk folder's real path); refuses names that
    /// could leave the folder.
    pub fn path_of(&self, file: &str) -> Result<PathBuf> {
        Ok(self.dir().join(item_name(file)?))
    }

    /// An I/O error naming the file the way the CLI always did: `folder/[sub/]name`.
    pub(crate) fn err(&self, sub: Option<&str>, name: &str, source: io::Error) -> Error {
        let mut path = PathBuf::from(&self.label);
        path.extend(sub);
        if !name.is_empty() {
            path.push(name);
        }
        Error::io(&path, source)
    }

    pub(crate) fn get(&self, sub: Option<&str>, name: &str) -> Result<Vec<u8>> {
        self.dir.read(sub, name).map_err(|e| self.err(sub, name, e))
    }

    pub(crate) fn put(&self, sub: Option<&str>, name: &str, bytes: &[u8]) -> Result<()> {
        self.dir.write(sub, name, bytes).map_err(|e| self.err(sub, name, e))
    }

    pub(crate) fn exists(&self, sub: Option<&str>, name: &str) -> Result<bool> {
        self.dir.exists(sub, name).map_err(|e| self.err(sub, name, e))
    }

    /// The item one file holds now (to check that nobody changed it since it was read).
    pub fn read_item(&self, file: &str) -> Result<Item> {
        self.read_doc(file).map(|(_, item)| item)
    }

    /// Read and parse one item file (with its whole tree, for patching).
    pub(crate) fn read_doc(&self, file: &str) -> Result<(ics::Component, Item)> {
        let bytes = self.get(None, item_name(file)?)?;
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
        let listing = self.dir.list(None).map_err(|e| self.err(None, "", e))?;
        let mut files: Vec<(String, Stamp)> = Vec::new();
        for entry in &listing {
            if !entry.is_dir && classify(&entry.name) == Kind::Item {
                files.push((entry.name.clone(), Stamp::of(entry)));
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
        if let Some(i) = index {
            i.retain(&names);
        }
        let (items, conflicts) = group(items, &names);
        Ok(Loaded { items, conflicts, warnings })
    }

    fn parse_file(&self, name: &str) -> Parsed {
        let bytes = match self.dir.read(None, name) {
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

/// An item file name: a plain `.ics` name that cannot leave the folder.
pub(crate) fn item_name(file: &str) -> Result<&str> {
    let plain = !file.is_empty() && !file.contains(['/', '\\']) && file != "." && file != ".." && classify(file) == Kind::Item;
    if plain { Ok(file) } else { Err(Error::Invalid(format!("`{file}` is not an item file name"))) }
}

/// A folder name as an id fragment.
fn slug(name: &str) -> String {
    name.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect::<String>().trim_matches('-').to_string()
}
