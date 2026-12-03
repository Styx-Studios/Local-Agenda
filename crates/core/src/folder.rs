//! A calendar is a folder (vdir): one `.ics` per item and a `calendar.json`.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::conflicts::{Conflict, group};
use crate::dir::{Dir, FsDir};
use crate::index::{Index, Parsed, Stamp};
use crate::names::{Kind, META_FILE, classify};
use crate::{CalendarInfo, Error, Item, Result, Subscription, convert, ics, ids};

/// `calendar.json` as an object, or an empty one when it is missing or not JSON.
fn read_meta(dir: &dyn Dir) -> Map<String, Value> {
    match dir.read(None, META_FILE).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
        Some(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

/// A string field of `calendar.json`, if it is one and not blank.
fn text_field(meta: &Map<String, Value>, key: &str) -> Option<String> {
    meta.get(key).and_then(Value::as_str).filter(|s| !s.trim().is_empty()).map(str::to_string)
}

/// The `subscription` object, read field by field (a broken one is no subscription).
fn subscription_field(meta: &Map<String, Value>) -> Option<Subscription> {
    let sub = meta.get("subscription")?.as_object()?;
    let url = sub.get("url")?.as_str()?.to_string();
    let minutes = sub.get("refresh_minutes").and_then(Value::as_u64).and_then(|m| u32::try_from(m).ok());
    Some(Subscription { url, refresh_minutes: crate::subscribe::clamp_refresh(minutes.unwrap_or(crate::subscribe::DEFAULT_REFRESH_MINUTES)) })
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
        // from the folder name. Each field is read on its own, so one odd value spoils nothing else.
        let meta = read_meta(dir.as_ref());
        let folder = Path::new(label).file_name().map_or_else(|| "Calendar".to_string(), |n| n.to_string_lossy().into_owned());
        let name = text_field(&meta, "name").unwrap_or(folder);
        let id = text_field(&meta, "id").unwrap_or_else(|| format!("folder-{}", slug(&name)));
        let subscription = subscription_field(&meta);
        let read_only = subscription.is_some() || meta.get("read_only").and_then(Value::as_bool).unwrap_or(false);
        let info = CalendarInfo { id, name, color: text_field(&meta, "color"), read_only, subscription };
        Ok(Calendar { dir, label: label.to_string(), info })
    }

    /// Make a disk folder a calendar: create it if needed and write `calendar.json`.
    pub fn create(dir: &Path, name: &str, color: Option<&str>) -> Result<Calendar> {
        Calendar::create_in(Arc::new(FsDir::create(dir)?), &dir.display().to_string(), name, color)
    }

    /// Make the folder behind `dir` a calendar by writing `calendar.json`.
    pub fn create_in(dir: Arc<dyn Dir>, label: &str, name: &str, color: Option<&str>) -> Result<Calendar> {
        let info =
            CalendarInfo { id: ids::new_id(), name: name.trim().to_string(), color: color.map(str::to_string), read_only: false, subscription: None };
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

    /// Mark the calendar read-only, or writable again (rewrites `calendar.json`). A subscription
    /// stays read-only: its items are replaced on every refresh.
    pub fn set_read_only(&mut self, read_only: bool) -> Result<()> {
        if !read_only && self.info.subscription.is_some() {
            return Err(Error::Refused(format!("calendar `{}` is a subscription: it stays read-only", self.info.name)));
        }
        self.info.read_only = read_only;
        self.save_info()
    }

    /// Refuse a change to the items of a read-only calendar.
    pub(crate) fn check_writable(&self) -> Result<()> {
        match (&self.info.subscription, self.info.read_only) {
            (Some(_), _) => Err(Error::Refused(format!(
                "calendar `{}` is a subscription (read-only): it changes only when it is refreshed from its link",
                self.info.name
            ))),
            (None, true) => Err(Error::Refused(format!("calendar `{}` is read-only (marked in its calendar.json)", self.info.name))),
            (None, false) => Ok(()),
        }
    }

    /// Writes `calendar.json`: the fields the app knows over what is there, so keys another
    /// program (or a newer version) wrote survive.
    pub(crate) fn save_info(&self) -> Result<()> {
        let mut meta = read_meta(self.dir.as_ref());
        let known = serde_json::to_value(&self.info).map_err(|e| Error::Invalid(e.to_string()))?;
        for key in ["id", "name", "color", "read_only", "subscription"] {
            meta.remove(key);
        }
        if let Value::Object(fields) = known {
            meta.extend(fields);
        }
        let bytes = serde_json::to_vec_pretty(&Value::Object(meta)).map_err(|e| Error::Invalid(e.to_string()))?;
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
