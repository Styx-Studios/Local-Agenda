//! What a file name in a calendar folder means: an item, the calendar's metadata, a conflict copy
//! left by a sync tool, or something that is not ours.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

pub const META_FILE: &str = "calendar.json";
/// The trash folder inside a calendar (it syncs with the calendar).
pub const TRASH_DIR: &str = ".lixeira";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A `.ics` file that may hold an item.
    Item,
    /// `calendar.json`.
    Meta,
    /// Sync-tool temporaries, trash marks, hidden files, `semana.md`, ...: never read, never touched.
    Ignored,
}

/// Which tool's naming a conflict copy follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictKind {
    /// `x.sync-conflict-20261201-101010-ABCDEFG.ics`
    Syncthing,
    /// `x-DESKTOP-ABC123.ics`
    OneDrive,
    /// `x (1).ics`, `x - Copy.ics`
    Generic,
    /// Two files that carry the same `UID` and match no pattern.
    SameUid,
}

pub fn classify(name: &str) -> Kind {
    if name == META_FILE {
        return Kind::Meta;
    }
    let lower = name.to_ascii_lowercase();
    // Dotfiles cover `.stfolder`, `.stversions`, `.trashed-*`, `.syncthing.*.tmp` and our own temporaries.
    let hidden = name.starts_with('.') || name.starts_with('~');
    if hidden || lower.ends_with(".tmp") || !lower.ends_with(".ics") { Kind::Ignored } else { Kind::Item }
}

/// If `name` looks like a conflict copy of another file, which file and by whose naming.
/// OneDrive and generic names are ambiguous on their own, so they count only when the original
/// is in `existing`.
pub fn copy_of(name: &str, existing: &HashSet<String>) -> Option<(String, ConflictKind)> {
    let stem = name.get(..name.len().checked_sub(4)?)?;
    if let Some(original) = syncthing_original(stem) {
        return Some((original, ConflictKind::Syncthing));
    }
    if let Some(original) = generic_original(stem).filter(|o| existing.contains(o)) {
        return Some((original, ConflictKind::Generic));
    }
    onedrive_original(stem, existing).map(|o| (o, ConflictKind::OneDrive))
}

fn syncthing_original(stem: &str) -> Option<String> {
    let at = stem.find(".sync-conflict-")?;
    let tail = &stem[at + ".sync-conflict-".len()..];
    let mut parts = tail.split('-');
    let (date, time) = (parts.next()?, parts.next()?);
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    (digits(date, 8) && digits(time, 6) && at > 0).then(|| format!("{}.ics", &stem[..at]))
}

fn generic_original(stem: &str) -> Option<String> {
    if let Some(base) = stem.strip_suffix(" - Copy").or_else(|| stem.strip_suffix(" - Cópia")) {
        return Some(format!("{base}.ics"));
    }
    let open = stem.rfind(" (")?;
    let n = stem[open + 2..].strip_suffix(')')?;
    (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).then(|| format!("{}.ics", &stem[..open]))
}

/// `base-MACHINE`: the longest prefix (cut at a `-`) whose `.ics` exists.
fn onedrive_original(stem: &str, existing: &HashSet<String>) -> Option<String> {
    stem.match_indices('-')
        .filter(|(i, _)| *i > 0 && i + 1 < stem.len())
        .map(|(i, _)| format!("{}.ics", &stem[..i]))
        .filter(|o| existing.contains(o))
        .next_back()
}

/// A file name for a new item with this `uid`: the uid when it is safe, else a cleaned form.
pub fn file_name_for(uid: &str) -> String {
    let clean: String = uid.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '@') { c } else { '_' }).collect();
    let clean = clean.trim_matches('.');
    let clean: String = clean.chars().take(120).collect();
    format!("{}.ics", if clean.is_empty() { "item" } else { &clean })
}
