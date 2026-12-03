mod common;

use common::{calendar, event_ics, read, write};
use localagenda_core::{Calendar, Error, Event, Item, When, Zone};

fn refused<T: std::fmt::Debug>(r: Result<T, Error>) -> String {
    match r {
        Err(Error::Refused(m)) => m,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn a_read_only_calendar_is_read_but_never_changed() {
    let tmp = tempfile::tempdir().expect("tmp");
    let mut cal = calendar(tmp.path());
    write(tmp.path(), "a.ics", &event_ics("a", ""));
    std::fs::create_dir_all(tmp.path().join(".lixeira")).expect("trash dir");
    write(&tmp.path().join(".lixeira"), "b.ics", &event_ics("b", ""));
    cal.set_read_only(true).expect("mark read-only");
    let cal = Calendar::open(tmp.path()).expect("reopen");
    assert!(cal.info().read_only);
    let loaded = cal.load(None).expect("load");
    assert_eq!(loaded.items.len(), 1, "reading works as before");
    let before = read(tmp.path(), "a.ics");

    let new = Event::new("n", "New", When::parse_input("2026-12-02T12:00", Zone::UTC).expect("time"));
    let message = refused(cal.save(&Item::Event(new)));
    assert!(message.contains("read-only"), "{message}");
    refused(cal.save(&loaded.items[0]));
    refused(cal.trash("a.ics"));
    refused(cal.restore("b.ics"));
    refused(cal.empty_trash());
    refused(cal.import_ics(&event_ics("c", ""), None));

    assert_eq!(read(tmp.path(), "a.ics"), before, "the item is untouched");
    assert!(!tmp.path().join("n.ics").exists() && !tmp.path().join("c.ics").exists());
    assert!(tmp.path().join(".lixeira/b.ics").exists());
}

#[test]
fn a_conflict_in_a_read_only_calendar_is_shown_but_not_settled() {
    let tmp = tempfile::tempdir().expect("tmp");
    let mut cal = calendar(tmp.path());
    write(tmp.path(), "a.ics", &event_ics("a", ""));
    write(tmp.path(), "a.sync-conflict-20261201-101010-ABCDEFG.ics", &event_ics("a", "LOCATION:there\r\n"));
    cal.set_read_only(true).expect("mark read-only");
    let conflict = cal.load(None).expect("load").conflicts.into_iter().next().expect("a conflict");
    refused(cal.resolve_conflict(&conflict, "a.ics"));
    assert!(tmp.path().join("a.sync-conflict-20261201-101010-ABCDEFG.ics").exists());
}

#[test]
fn marking_writable_again_allows_changes() {
    let tmp = tempfile::tempdir().expect("tmp");
    let mut cal = calendar(tmp.path());
    cal.set_read_only(true).expect("on");
    cal.set_read_only(false).expect("off");
    let cal = Calendar::open(tmp.path()).expect("reopen");
    assert!(!cal.info().read_only);
    let new = Event::new("n", "New", When::parse_input("2026-12-02T12:00", Zone::UTC).expect("time"));
    cal.save(&Item::Event(new)).expect("a writable calendar saves");
}

#[test]
fn renaming_a_read_only_calendar_keeps_it_read_only() {
    let tmp = tempfile::tempdir().expect("tmp");
    let mut cal = calendar(tmp.path());
    cal.set_read_only(true).expect("on");
    cal.set_info("Shared", Some("#336699")).expect("rename is about the calendar, not its items");
    let cal = Calendar::open(tmp.path()).expect("reopen");
    assert_eq!(cal.info().name, "Shared");
    assert!(cal.info().read_only);
}

#[test]
fn keys_written_by_another_program_survive_a_rewrite() {
    let tmp = tempfile::tempdir().expect("tmp");
    write(
        tmp.path(),
        "calendar.json",
        r##"{"id":"x1","name":"Theirs","color":"#112233","displayorder":3,"other":{"nested":[1,2]}}"##,
    );
    let mut cal = Calendar::open(tmp.path()).expect("open");
    cal.set_read_only(true).expect("on");
    cal.set_info("Ours", None).expect("rename");
    let json: serde_json::Value = serde_json::from_str(&read(tmp.path(), "calendar.json")).expect("json");
    assert_eq!(json["id"], "x1");
    assert_eq!(json["name"], "Ours");
    assert_eq!(json["displayorder"], 3);
    assert_eq!(json["other"]["nested"][1], 2);
    assert_eq!(json["read_only"], true);
    assert!(json.get("color").is_none(), "a cleared color is removed, not left stale");
}

#[test]
fn an_odd_read_only_value_does_not_spoil_the_rest() {
    let tmp = tempfile::tempdir().expect("tmp");
    write(tmp.path(), "calendar.json", r#"{"id":"x1","name":"Mine","read_only":"yes please"}"#);
    let cal = Calendar::open(tmp.path()).expect("open");
    assert_eq!(cal.info().name, "Mine");
    assert_eq!(cal.info().id, "x1");
    assert!(!cal.info().read_only, "only a real `true` marks it");
}
