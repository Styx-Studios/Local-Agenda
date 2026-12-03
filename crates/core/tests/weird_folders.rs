mod common;

use std::time::Instant;

use common::{calendar, event_ics, write};
use localagenda_core::{Calendar, Index};

#[test]
fn an_empty_folder_loads_empty_and_a_missing_one_is_an_error() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = Calendar::open(tmp.path()).expect("open");
    let loaded = cal.load(None).expect("load");
    assert!(loaded.items.is_empty() && loaded.conflicts.is_empty() && loaded.warnings.is_empty());
    assert_eq!(cal.info().name, tmp.path().file_name().expect("name").to_string_lossy());
    assert!(Calendar::open(&tmp.path().join("nope")).is_err());
}

#[test]
fn broken_files_become_warnings_and_do_not_stop_the_good_ones() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = calendar(tmp.path());
    write(tmp.path(), "good.ics", &event_ics("good", ""));
    write(tmp.path(), "empty.ics", "");
    write(tmp.path(), "garbage.ics", "this is not a calendar\r\nat all\r\n");
    write(tmp.path(), "cut.ics", "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:cut\r\nDTSTART:20261203T140000Z\r\nSUMMARY:cut off");
    write(tmp.path(), "nodate.ics", "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:nodate\r\nSUMMARY:x\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
    std::fs::write(tmp.path().join("binary.ics"), [0xff, 0xfe, 0x00, 0x42, 0x80]).expect("write");
    let loaded = cal.load(None).expect("load");
    let uids: Vec<&str> = loaded.items.iter().map(|i| i.uid()).collect();
    assert_eq!(uids, ["cut", "good"], "the good file and the unterminated-but-readable one are items");
    let warned: Vec<&str> = loaded.warnings.iter().map(|w| w.file.as_str()).collect();
    for f in ["empty.ics", "garbage.ics", "cut.ics", "nodate.ics", "binary.ics"] {
        assert!(warned.contains(&f), "{f} should warn: {warned:?}");
    }
    // Broken files are never rewritten or removed.
    assert_eq!(std::fs::read(tmp.path().join("binary.ics")).expect("read"), [0xff, 0xfe, 0x00, 0x42, 0x80]);
}

#[test]
fn files_that_are_not_ours_are_ignored_and_left_alone() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = calendar(tmp.path());
    write(tmp.path(), "a.ics", &event_ics("a", ""));
    write(tmp.path(), "semana.md", "# week\n");
    write(tmp.path(), "etiquetas.txt", "x\n");
    write(tmp.path(), "~syncthing~a.ics.tmp", "partial");
    write(tmp.path(), ".syncthing.b.ics.tmp", "partial");
    write(tmp.path(), ".trashed-1700000000-c.ics", &event_ics("trashed", ""));
    write(tmp.path(), "b.ics.tmp", &event_ics("tmp", ""));
    write(tmp.path(), "A-UPPER.ICS", &event_ics("upper", ""));
    for dir in [".stfolder", ".stversions", ".lixeira", "subfolder"] {
        std::fs::create_dir_all(tmp.path().join(dir)).expect("mkdir");
        write(&tmp.path().join(dir), "inside.ics", &event_ics("inside", ""));
    }
    let loaded = cal.load(None).expect("load");
    let mut uids: Vec<&str> = loaded.items.iter().map(|i| i.uid()).collect();
    uids.sort_unstable();
    assert_eq!(uids, ["a", "upper"]);
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
}

#[test]
fn a_broken_calendar_json_falls_back_to_the_folder_name() {
    let tmp = tempfile::tempdir().expect("tmp");
    write(tmp.path(), "calendar.json", "{ not json");
    let cal = Calendar::open(tmp.path()).expect("open");
    assert!(cal.info().id.starts_with("folder-"));
    assert_eq!(std::fs::read_to_string(tmp.path().join("calendar.json")).expect("read"), "{ not json", "not rewritten by opening");
}

#[test]
fn path_traversal_in_file_names_is_refused() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = calendar(tmp.path());
    for bad in ["../x.ics", "a/b.ics", "..", "a\\b.ics", "", ".hidden.ics", "calendar.json", "note.md"] {
        assert!(cal.path_of(bad).is_err(), "{bad} must be refused");
    }
}

#[test]
fn five_thousand_items_load_and_the_index_makes_the_second_read_cheap() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal_dir = tmp.path().join("big");
    let cal = calendar(&cal_dir);
    for n in 0..5000 {
        let uid = format!("item-{n:05}");
        write(
            &cal_dir,
            &format!("{uid}.ics"),
            &event_ics(&uid, "RRULE:FREQ=WEEKLY;COUNT=4\r\nDESCRIPTION:padding padding padding padding padding\r\n"),
        );
    }
    let t0 = Instant::now();
    let cold = cal.load(None).expect("load");
    let cold_t = t0.elapsed();
    assert_eq!((cold.items.len(), cold.warnings.len(), cold.conflicts.len()), (5000, 0, 0));

    let index_path = tmp.path().join("cache").join("big.json");
    let mut index = Index::open(&index_path);
    let t1 = Instant::now();
    let first = cal.load(Some(&mut index)).expect("load");
    let first_t = t1.elapsed();
    index.save().expect("save index");
    let mut index = Index::open(&index_path);
    assert_eq!(index.len(), 5000, "the index was saved and reloaded");
    let t2 = Instant::now();
    let warm = cal.load(Some(&mut index)).expect("load");
    let warm_t = t2.elapsed();
    assert_eq!(warm, first);
    assert_eq!(warm.items.len(), 5000);
    println!("5000 items: files only {cold_t:?}; building the index {first_t:?}; from the index {warm_t:?}");
    // Generous bounds, so a slow CI machine does not flake; the printed numbers are the record.
    assert!(cold_t.as_secs() < 20 && warm_t.as_secs() < 20);

    // A deleted index is rebuilt; a corrupt one is ignored.
    std::fs::write(&index_path, "garbage").expect("write");
    let mut rebuilt = Index::open(&index_path);
    assert!(rebuilt.is_empty());
    assert_eq!(cal.load(Some(&mut rebuilt)).expect("load").items.len(), 5000);
}

/// A folder kept by another program (the server assistant writes one `.ics` per item, named after
/// its uid with `@`, plus `calendar.json`): events in UTC with a relative alarm and tasks due on a
/// date are read with their reminders.
#[test]
fn a_folder_written_by_another_program_loads_with_reminders_and_dated_tasks() {
    use localagenda_core::{Item, When};
    let tmp = tempfile::tempdir().expect("tmp");
    write(tmp.path(), "calendar.json", r#"{"id":"hame","name":"Hame"}"#);
    write(
        tmp.path(),
        "0b9f3c1e-7d2a-5e4b-9c8d-1a2b3c4d5e6f@taylorserver.ics",
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Hame//PT\r\nBEGIN:VEVENT\r\nUID:0b9f3c1e-7d2a-5e4b-9c8d-1a2b3c4d5e6f@taylorserver\r\nDTSTAMP:20261203T040000Z\r\nDTSTART:20261204T123000Z\r\nDTEND:20261204T133000Z\r\nSUMMARY:Dentista\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nDESCRIPTION:Dentista\r\nTRIGGER:-PT15M\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
    );
    write(
        tmp.path(),
        "7c1d2e3f-0000-5000-8000-abcdefabcdef@taylorserver.ics",
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Hame//PT\r\nBEGIN:VTODO\r\nUID:7c1d2e3f-0000-5000-8000-abcdefabcdef@taylorserver\r\nDTSTAMP:20261203T040000Z\r\nDUE;VALUE=DATE:20261205\r\nSUMMARY:Pagar boleto\r\nEND:VTODO\r\nEND:VCALENDAR\r\n",
    );
    let cal = Calendar::open(tmp.path()).expect("open");
    assert_eq!(cal.info().name, "Hame");
    let loaded = cal.load(None).expect("load");
    assert!(loaded.warnings.is_empty() && loaded.conflicts.is_empty(), "{:?} {:?}", loaded.warnings, loaded.conflicts);
    assert_eq!(loaded.items.len(), 2);
    for item in &loaded.items {
        match item {
            Item::Event(e) => {
                assert_eq!(e.title, "Dentista");
                assert_eq!(e.reminders.iter().map(|r| r.minutes_before).collect::<Vec<_>>(), [15]);
            }
            Item::Task(t) => {
                assert_eq!(t.title, "Pagar boleto");
                assert!(matches!(t.due, Some(When::Date(d)) if d.to_string() == "2026-12-05"), "{:?}", t.due);
            }
        }
    }
}

/// A `calendar.json` with only a name (no id) still names the calendar.
#[test]
fn a_calendar_json_with_only_a_name_is_read() {
    let tmp = tempfile::tempdir().expect("tmp");
    write(tmp.path(), "calendar.json", r#"{"name":"Hame"}"#);
    assert_eq!(Calendar::open(tmp.path()).expect("open").info().name, "Hame");
}
