//! Conflicts are per item: a sync tool that cannot merge two edits of one file keeps both. Here
//! they are found from the file names (and the `UID`s), shown side by side, and none is dropped.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::names::{ConflictKind, copy_of};
use crate::{Item, Zone};

/// One file's copy of the item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub file: String,
    pub item: Item,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conflict {
    pub uid: String,
    pub kind: ConflictKind,
    /// The original file first, then the copies by name.
    pub versions: Vec<Version>,
    /// The file to keep when the user has no opinion: the highest `SEQUENCE`, then the latest
    /// `LAST-MODIFIED`, then the original.
    pub suggested: String,
}

/// Split the loaded items into the ones to show and the conflicts. `names` are all the `.ics`
/// names of the folder (OneDrive and generic copies are only recognized next to their original).
pub(crate) fn group(items: Vec<Item>, names: &HashSet<String>) -> (Vec<Item>, Vec<Conflict>) {
    let by_file: HashMap<String, &Item> = items.iter().filter_map(|i| i.file().map(|f| (f.to_string(), i))).collect();
    let mut copies: BTreeMap<String, Vec<(ConflictKind, Version)>> = BTreeMap::new();
    let mut is_copy: HashSet<String> = HashSet::new();
    for item in &items {
        let Some(file) = item.file() else { continue };
        let Some((original, kind)) = copy_of(file, names) else { continue };
        if !by_file.get(&original).is_some_and(|b| b.uid() == item.uid()) {
            continue;
        }
        is_copy.insert(file.to_string());
        copies.entry(original).or_default().push((kind, Version { file: file.to_string(), item: item.clone() }));
    }
    let mut conflicts = Vec::new();
    for (original, mut list) in copies {
        list.sort_by(|a, b| a.1.file.cmp(&b.1.file));
        let Some(base) = by_file.get(&original) else { continue };
        let kind = list.first().map_or(ConflictKind::Generic, |c| c.0);
        let mut versions = vec![Version { file: original, item: (*base).clone() }];
        versions.extend(list.into_iter().map(|c| c.1));
        conflicts.push(make(base.uid().to_string(), kind, versions));
    }
    let mut shown: Vec<Item> = items.into_iter().filter(|i| i.file().is_none_or(|f| !is_copy.contains(f))).collect();
    shown.sort_by(|a, b| a.file().cmp(&b.file()));
    // Same UID in files that match no pattern: keep the first, report the rest as a conflict.
    let mut seen: BTreeMap<String, Vec<Item>> = BTreeMap::new();
    for item in shown {
        seen.entry(item.uid().to_string()).or_default().push(item);
    }
    let mut out = Vec::new();
    for (uid, group) in seen {
        if group.len() > 1 {
            let versions = group.iter().filter_map(|i| i.file().map(|f| Version { file: f.to_string(), item: i.clone() })).collect();
            conflicts.push(make(uid, ConflictKind::SameUid, versions));
        }
        out.extend(group.into_iter().take(1));
    }
    out.sort_by(|a, b| a.file().cmp(&b.file()));
    conflicts.sort_by(|a, b| (&a.uid, &a.suggested).cmp(&(&b.uid, &b.suggested)));
    (out, conflicts)
}

fn make(uid: String, kind: ConflictKind, versions: Vec<Version>) -> Conflict {
    let key = |v: &Version| match &v.item {
        Item::Event(e) => (e.sequence, e.last_modified.as_ref().map(|w| w.instant(Zone::UTC))),
        Item::Task(t) => (t.sequence, t.last_modified.as_ref().map(|w| w.instant(Zone::UTC))),
    };
    let mut best = versions.first();
    for v in &versions {
        if best.is_some_and(|b| key(v) > key(b)) {
            best = Some(v);
        }
    }
    let suggested = best.map(|v| v.file.clone()).unwrap_or_default();
    Conflict { uid, kind, versions, suggested }
}
