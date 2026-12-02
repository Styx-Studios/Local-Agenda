//! The core running on `MemDir` only (no disk): proves the `Dir` trait carries every operation.

mod common;

use std::sync::Arc;

use common::event_ics;
use localagenda_core::{Calendar, ConflictKind, Dir, Event, Index, Item, MemDir, When, Zone};

fn mem() -> (Arc<MemDir>, Calendar) {
    let dir = Arc::new(MemDir::new());
    let cal = Calendar::create_in(dir.clone(), "memory:work", "Work", Some("#336699")).expect("create");
    (dir, cal)
}

fn put(dir: &MemDir, name: &str, text: &str) {
    dir.write(None, name, text.as_bytes()).expect("write a fixture");
}

#[test]
fn create_and_open_use_calendar_json() {
    let (dir, cal) = mem();
    assert_eq!(cal.info().name, "Work");
    let again = Calendar::open_in(dir.clone(), "memory:work").expect("open");
    assert_eq!(again.info(), cal.info());
    // Without calendar.json the label's last segment stands in.
    let bare = Calendar::open_in(Arc::new(MemDir::new()), "SAF/Family").expect("open");
    assert_eq!(bare.info().name, "Family");
}

#[test]
fn save_load_and_unchanged_items_are_not_rewritten() {
    let (dir, cal) = mem();
    let e = Event::new("m1", "Lunch", When::parse_input("2026-12-02T12:00", Zone::UTC).expect("time"));
    let saved = cal.save(&Item::Event(e)).expect("save");
    assert_eq!(saved.file(), Some("m1.ics"));
    let stamp = dir.stat(None, "m1.ics").expect("stat").expect("exists");
    cal.save(&saved).expect("save again");
    assert_eq!(dir.stat(None, "m1.ics").expect("stat"), Some(stamp), "an unchanged item is not rewritten");
    let loaded = cal.load(None).expect("load");
    assert_eq!(loaded.items.len(), 1);
    assert!(loaded.warnings.is_empty());
}

#[test]
fn the_index_is_keyed_by_the_listing() {
    let (dir, cal) = mem();
    put(&dir, "a.ics", &event_ics("a", ""));
    let mut index = Index::in_memory();
    cal.load(Some(&mut index)).expect("load");
    assert_eq!(index.len(), 1);
    put(&dir, "a.ics", &event_ics("a", "SEQUENCE:1\r\n"));
    cal.load(Some(&mut index)).expect("load");
    assert_eq!(index.len(), 1);
    dir.remove(None, "a.ics").expect("remove");
    cal.load(Some(&mut index)).expect("load");
    assert!(index.is_empty(), "files that are gone leave the index");
}

#[test]
fn trash_restore_and_empty() {
    let (dir, cal) = mem();
    assert!(cal.list_trash().expect("list").is_empty(), "no trash folder yet is an empty trash");
    put(&dir, "a.ics", &event_ics("a", ""));
    assert_eq!(cal.trash("a.ics").expect("trash"), "a.ics");
    assert!(!dir.exists(None, "a.ics").expect("exists") && dir.exists(Some(".lixeira"), "a.ics").expect("exists"));
    assert!(cal.load(None).expect("load").items.is_empty());
    put(&dir, "a.ics", &event_ics("a", ""));
    assert_eq!(cal.trash("a.ics").expect("trash"), "a-2.ics");
    assert_eq!(cal.list_trash().expect("list").len(), 2);
    cal.restore("a.ics").expect("restore");
    assert!(dir.exists(None, "a.ics").expect("exists"));
    assert_eq!(cal.empty_trash().expect("empty"), 1);
    assert!(cal.list_trash().expect("list").is_empty());
    assert!(cal.trash("missing.ics").is_err());
}

#[test]
fn resolving_a_conflict_keeps_the_chosen_content_and_trashes_the_rest() {
    let (dir, cal) = mem();
    put(&dir, "a.ics", &event_ics("a", "SEQUENCE:1\r\nX-TITLE:mine\r\n"));
    let copy = "a.sync-conflict-20261201-101010-ABCDEFG.ics";
    put(&dir, copy, &event_ics("a", "SEQUENCE:2\r\nX-TITLE:theirs\r\n"));
    let loaded = cal.load(None).expect("load");
    let conflict = loaded.conflicts.first().expect("a conflict");
    assert_eq!(conflict.kind, ConflictKind::Syncthing);
    cal.resolve_conflict(conflict, copy).expect("resolve");
    let theirs = String::from_utf8(dir.read(None, "a.ics").expect("read")).expect("utf8");
    assert!(theirs.contains("X-TITLE:theirs"));
    assert!(!dir.exists(None, copy).expect("exists"));
    let trashed = cal.list_trash().expect("list");
    assert_eq!(trashed.len(), 2, "the copy and the old original are both kept");
    assert!(cal.load(None).expect("load").conflicts.is_empty());
}

#[test]
fn import_and_export_round_trip() {
    let (_dir, cal) = mem();
    let report = cal.import_ics(&event_ics("i1", ""), Some("agent")).expect("import");
    assert_eq!(report.created, ["i1.ics"]);
    let again = cal.import_ics(&event_ics("i1", ""), None).expect("import");
    assert_eq!(again.skipped, ["i1"]);
    assert!(cal.export_ics(None).expect("export").contains("UID:i1"));
}

#[test]
fn unsafe_names_are_refused_on_every_dir() {
    let (dir, cal) = mem();
    for bad in ["../x.ics", "a/b.ics", "..", ".", "", r"a\b.ics", "notes.txt", ".hidden.ics"] {
        assert!(cal.path_of(bad).is_err(), "{bad:?}");
        assert!(cal.trash(bad).is_err(), "{bad:?}");
    }
    for bad in ["../x", "a/b", "..", ""] {
        assert!(dir.write(None, bad, b"x").is_err(), "{bad:?}");
        assert!(dir.read(Some(bad), "a.ics").is_err(), "{bad:?}");
    }
    assert!(cal.restore("../a.ics").is_err());
}
