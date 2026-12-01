mod common;

use common::{calendar, event_ics, ics, read, write};
use localagenda_core::{Calendar, Event, Item, Reminder, Task, When, Zone};

fn load_one(cal: &Calendar) -> Item {
    let loaded = cal.load(None).expect("load");
    assert_eq!(loaded.items.len(), 1, "{loaded:?}");
    loaded.items[0].clone()
}

#[test]
fn a_simple_event_is_read_and_an_unchanged_save_does_not_touch_the_file() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = calendar(tmp.path());
    // Odd folding and LF line ends on purpose: if the file were rewritten, the bytes would change.
    let text = "BEGIN:VCALENDAR\nVERSION:2.0\nBEGIN:VEVENT\nUID:a1\nDTSTART:20261203T140000Z\nDTEND:20261203T150000Z\nSUMMARY:Dentist\\, 3rd\n floor\nLOCATION:Rua A\nEND:VEVENT\nEND:VCALENDAR\n";
    write(tmp.path(), "a1.ics", text);
    let Item::Event(e) = load_one(&cal) else { panic!("not an event") };
    assert_eq!(e.title, "Dentist, 3rdfloor");
    assert_eq!(e.location.as_deref(), Some("Rua A"));
    cal.save(&Item::Event(e)).expect("save");
    assert_eq!(read(tmp.path(), "a1.ics"), text);
}

#[test]
fn an_edit_changes_only_what_changed_and_keeps_unknown_properties_and_components() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = calendar(tmp.path());
    let extra = "X-CUSTOM;X-PARAM=\"a:b\":Some value\r\nCATEGORIES:work,home\r\nURL:https://example.com/x\r\nBEGIN:X-WEIRD\r\nX-IN:1\r\nEND:X-WEIRD\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER;VALUE=DATE-TIME:20261203T130000Z\r\nEND:VALARM\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT10M\r\nEND:VALARM\r\n";
    let text = event_ics("keep", extra).replace("PRODID", "X-WR-CALNAME:Other\r\nPRODID");
    write(tmp.path(), "keep.ics", &text);
    let Item::Event(mut e) = load_one(&cal) else { panic!("not an event") };
    assert_eq!(e.reminders, vec![Reminder { minutes_before: 10 }]);
    e.title = "Renamed".into();
    e.reminders = vec![Reminder { minutes_before: 30 }];
    let Item::Event(saved) = cal.save(&Item::Event(e)).expect("save") else { panic!("not an event") };
    assert_eq!(saved.sequence, 1);
    let out = read(tmp.path(), "keep.ics");
    for kept in [
        "X-CUSTOM;X-PARAM=\"a:b\":Some value",
        "CATEGORIES:work,home",
        "URL:https://example.com/x",
        "BEGIN:X-WEIRD",
        "X-IN:1",
        "X-WR-CALNAME:Other",
        "TRIGGER;VALUE=DATE-TIME:20261203T130000Z",
    ] {
        assert!(out.contains(kept), "{kept} was lost:\n{out}");
    }
    assert!(out.contains("SUMMARY:Renamed") && out.contains("TRIGGER:-PT30M") && !out.contains("-PT10M"), "{out}");
}

#[test]
fn an_all_day_event_a_zoned_one_and_a_recurring_one_with_exdate_round_trip() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = calendar(tmp.path());
    let mut allday = Event::new("allday", "Holiday", When::parse_input("2026-12-25", Zone::UTC).expect("date"));
    allday.end = Some(When::parse_input("2026-12-26", Zone::UTC).expect("date"));
    let tz = Zone::named("America/Sao_Paulo").expect("zone");
    let mut zoned = Event::new("zoned", "Call", When::parse_input("2026-12-02T09:30", tz).expect("time"));
    zoned.end = Some(When::parse_input("2026-12-02T10:00", tz).expect("time"));
    zoned.location = Some("Room; 2, \"north\"".into());
    zoned.notes = Some("line one\nline two, with comma; and semicolon\\".into());
    let mut weekly = Event::new("weekly", "Standup", When::parse_input("2026-12-07T09:00", tz).expect("time"));
    weekly.recurrence = Some("FREQ=WEEKLY;BYDAY=MO;COUNT=10".into());
    weekly.exdates = vec![When::parse_input("2026-12-14T09:00", tz).expect("time")];
    for e in [&allday, &zoned, &weekly] {
        let saved = cal.save(&Item::Event(e.clone())).expect("save");
        let Item::Event(mut back) = saved else { panic!("not an event") };
        // The fields that the file system and the clock decide are not part of the comparison.
        back.file = None;
        back.sequence = 0;
        back.last_modified = None;
        assert_eq!(&back, e);
    }
    let text = read(tmp.path(), "weekly.ics");
    assert!(text.contains("DTSTART;TZID=America/Sao_Paulo:20261207T090000"), "{text}");
    assert!(text.contains("EXDATE;TZID=America/Sao_Paulo:20261214T090000"), "{text}");
    assert!(read(tmp.path(), "allday.ics").contains("DTSTART;VALUE=DATE:20261225"));
    // Reading everything back from disk gives the same three events.
    let loaded = cal.load(None).expect("load");
    assert_eq!(loaded.items.len(), 3);
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
}

#[test]
fn a_task_round_trips_and_completing_it_sets_status_and_completed() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = calendar(tmp.path());
    let mut t = Task::new("t1", "Pay the bill");
    t.due = When::parse_input("2026-12-10", Zone::UTC);
    t.priority = Some(2);
    t.notes = Some("with receipt".into());
    cal.save(&Item::Task(t.clone())).expect("save");
    let Item::Task(mut back) = load_one(&cal) else { panic!("not a task") };
    assert!(!back.done && back.priority == Some(2) && back.due == t.due);
    back.done = true;
    let Item::Task(done) = cal.save(&Item::Task(back)).expect("save") else { panic!("not a task") };
    assert!(done.done && done.completed_at.is_some());
    let text = read(tmp.path(), "t1.ics");
    assert!(text.contains("STATUS:COMPLETED") && text.contains("PERCENT-COMPLETE:100") && text.contains("COMPLETED:"), "{text}");
}

#[test]
fn long_lines_are_folded_at_75_octets_and_read_back() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = calendar(tmp.path());
    let mut e = Event::new("long", &"ação ".repeat(60), When::parse_input("2026-12-01T10:00", Zone::UTC).expect("time"));
    e.notes = Some("x".repeat(500));
    cal.save(&Item::Event(e.clone())).expect("save");
    let text = read(tmp.path(), "long.ics");
    assert!(text.split("\r\n").all(|l| l.len() <= 75), "a line is longer than 75 octets");
    let Item::Event(back) = load_one(&cal) else { panic!("not an event") };
    assert_eq!((back.title, back.notes), (e.title, e.notes));
}

#[test]
fn a_file_with_an_override_instance_and_a_timezone_keeps_both() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = calendar(tmp.path());
    let body = "BEGIN:VTIMEZONE\r\nTZID:Custom/Zone\r\nEND:VTIMEZONE\r\nBEGIN:VEVENT\r\nUID:r1\r\nDTSTART;TZID=Custom/Zone:20261201T090000\r\nRRULE:FREQ=DAILY;COUNT=3\r\nSUMMARY:Daily\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:r1\r\nRECURRENCE-ID;TZID=Custom/Zone:20261202T090000\r\nDTSTART;TZID=Custom/Zone:20261202T100000\r\nSUMMARY:Daily (moved)\r\nEND:VEVENT\r\n";
    write(tmp.path(), "r1.ics", &ics(body));
    let Item::Event(mut e) = load_one(&cal) else { panic!("not an event") };
    assert_eq!(e.title, "Daily");
    e.title = "Daily sync".into();
    cal.save(&Item::Event(e)).expect("save");
    let out = read(tmp.path(), "r1.ics");
    assert!(
        out.contains("BEGIN:VTIMEZONE") && out.contains("RECURRENCE-ID;TZID=Custom/Zone:20261202T090000") && out.contains("SUMMARY:Daily (moved)"),
        "{out}"
    );
}
