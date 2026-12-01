mod common;

use common::{calendar, event_ics, write};
use localagenda_core::{ConflictKind, Item};

fn seq(uid: &str, sequence: u32, modified: &str, title: &str) -> String {
    event_ics(uid, &format!("SEQUENCE:{sequence}\r\nLAST-MODIFIED:{modified}\r\nX-TITLE:{title}\r\n"))
}

#[test]
fn the_three_naming_patterns_are_found_and_both_versions_are_listed() {
    let cases = [
        ("a.sync-conflict-20261201-101010-ABCDEFG.ics", ConflictKind::Syncthing),
        ("a-DESKTOP-4F2K.ics", ConflictKind::OneDrive),
        ("a (1).ics", ConflictKind::Generic),
        ("a - Copy.ics", ConflictKind::Generic),
    ];
    for (copy, kind) in cases {
        let tmp = tempfile::tempdir().expect("tmp");
        let cal = calendar(tmp.path());
        write(tmp.path(), "a.ics", &seq("a", 1, "20261201T090000Z", "mine"));
        write(tmp.path(), copy, &seq("a", 2, "20261201T110000Z", "theirs"));
        let loaded = cal.load(None).expect("load");
        assert_eq!(loaded.items.len(), 1, "{copy}: the copy must not show as a second item");
        assert_eq!(loaded.conflicts.len(), 1, "{copy}");
        let c = &loaded.conflicts[0];
        assert_eq!((c.kind, c.uid.as_str()), (kind, "a"), "{copy}");
        let files: Vec<&str> = c.versions.iter().map(|v| v.file.as_str()).collect();
        assert_eq!(files, ["a.ics", copy], "both versions are listed, original first");
        assert_eq!(c.suggested, copy, "higher SEQUENCE wins the suggestion");
        // Nothing was removed from disk.
        assert!(tmp.path().join("a.ics").exists() && tmp.path().join(copy).exists());
    }
}

#[test]
fn later_last_modified_breaks_a_sequence_tie_and_the_original_wins_a_full_tie() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = calendar(tmp.path());
    write(tmp.path(), "a.ics", &seq("a", 1, "20261201T090000Z", "mine"));
    write(tmp.path(), "a (1).ics", &seq("a", 1, "20261201T120000Z", "theirs"));
    assert_eq!(cal.load(None).expect("load").conflicts[0].suggested, "a (1).ics");
    write(tmp.path(), "a (1).ics", &seq("a", 1, "20261201T090000Z", "theirs"));
    assert_eq!(cal.load(None).expect("load").conflicts[0].suggested, "a.ics");
}

#[test]
fn names_that_only_look_like_copies_stay_ordinary_items() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = calendar(tmp.path());
    // A UUID-style name that extends another name, with a different UID: two unrelated events.
    write(tmp.path(), "abc.ics", &event_ics("abc", ""));
    write(tmp.path(), "abc-def.ics", &event_ics("abc-def", ""));
    // A copy pattern whose original is not there is just an item.
    write(tmp.path(), "lone (1).ics", &event_ics("lone", ""));
    let loaded = cal.load(None).expect("load");
    assert_eq!(loaded.items.len(), 3);
    assert!(loaded.conflicts.is_empty(), "{:?}", loaded.conflicts);
}

#[test]
fn two_files_with_the_same_uid_and_no_pattern_are_reported_not_merged() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = calendar(tmp.path());
    write(tmp.path(), "one.ics", &event_ics("same", ""));
    write(tmp.path(), "two.ics", &event_ics("same", "SEQUENCE:3\r\n"));
    let loaded = cal.load(None).expect("load");
    assert_eq!(loaded.items.len(), 1);
    assert_eq!(loaded.conflicts[0].kind, ConflictKind::SameUid);
    assert_eq!(loaded.conflicts[0].versions.len(), 2);
    assert_eq!(loaded.conflicts[0].suggested, "two.ics");
}

#[test]
fn several_copies_of_one_original_are_all_kept_in_one_conflict() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = calendar(tmp.path());
    write(tmp.path(), "a.ics", &seq("a", 0, "20261201T090000Z", "o"));
    write(tmp.path(), "a.sync-conflict-20261201-101010-AAAAAAA.ics", &seq("a", 1, "20261201T100000Z", "x"));
    write(tmp.path(), "a.sync-conflict-20261201-111111-BBBBBBB.ics", &seq("a", 1, "20261201T110000Z", "y"));
    let loaded = cal.load(None).expect("load");
    assert_eq!((loaded.items.len(), loaded.conflicts.len(), loaded.conflicts[0].versions.len()), (1, 1, 3));
}

#[test]
fn resolving_keeps_the_choice_and_trashes_everything_else_including_the_old_original() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = calendar(tmp.path());
    write(tmp.path(), "a.ics", &event_ics("a", "X-WHO:original\r\n"));
    write(tmp.path(), "a (1).ics", &event_ics("a", "X-WHO:copy\r\n"));
    let conflict = cal.load(None).expect("load").conflicts.remove(0);
    cal.resolve_conflict(&conflict, "a (1).ics").expect("resolve");
    let after = cal.load(None).expect("load");
    assert!(after.conflicts.is_empty() && after.items.len() == 1);
    assert!(common::read(tmp.path(), "a.ics").contains("X-WHO:copy"));
    let trash = cal.list_trash().expect("trash");
    let mut names: Vec<_> = trash.iter().map(|t| t.file.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["a (1).ics", "a.ics"], "neither version was lost");
    assert!(trash.iter().all(|t| matches!(t.item, Some(Item::Event(_)))));
}
