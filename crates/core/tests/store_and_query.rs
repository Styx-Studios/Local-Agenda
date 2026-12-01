mod common;

use chrono::{NaiveDate, NaiveTime, TimeZone, Utc};
use common::{calendar, event_ics, ics, read, write};
use localagenda_core::query::{events_between, free_slots, tasks};
use localagenda_core::recur::expand;
use localagenda_core::{Event, Item, Task, When, Zone};

fn utc(y: i32, m: u32, d: u32, h: u32) -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(y, m, d, h, 0, 0).single().expect("valid time")
}

#[test]
fn deleting_moves_to_the_trash_and_restoring_brings_it_back() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = calendar(tmp.path());
    write(tmp.path(), "a.ics", &event_ics("a", ""));
    let name = cal.trash("a.ics").expect("trash");
    assert_eq!(name, "a.ics");
    assert!(!tmp.path().join("a.ics").exists() && tmp.path().join(".lixeira/a.ics").exists());
    assert!(cal.load(None).expect("load").items.is_empty(), "the trash is not part of the calendar");
    assert_eq!(cal.list_trash().expect("list")[0].item.as_ref().map(Item::uid), Some("a"));
    // Same name again: both stay in the trash.
    write(tmp.path(), "a.ics", &event_ics("a", ""));
    assert_eq!(cal.trash("a.ics").expect("trash"), "a-2.ics");
    assert_eq!(cal.list_trash().expect("list").len(), 2);
    cal.restore("a.ics").expect("restore");
    assert!(tmp.path().join("a.ics").exists());
    // Only the explicit call removes anything for good.
    assert_eq!(cal.empty_trash().expect("empty"), 1);
    assert!(cal.list_trash().expect("list").is_empty());
}

#[test]
fn the_origin_is_written_read_and_survives_other_edits() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = calendar(tmp.path());
    let mut e = Event::new("o1", "Lunch", When::parse_input("2026-12-02T12:00", Zone::UTC).expect("time"));
    e.origin = Some("hameko".into());
    cal.save(&Item::Event(e)).expect("save");
    assert!(read(tmp.path(), "o1.ics").contains("X-LOCALAGENDA-ORIGEM:hameko"));
    let Item::Event(mut back) = cal.load(None).expect("load").items.remove(0) else { panic!("not an event") };
    assert_eq!(back.origin.as_deref(), Some("hameko"));
    back.location = Some("Cafe".into());
    cal.save(&Item::Event(back)).expect("save");
    assert!(read(tmp.path(), "o1.ics").contains("X-LOCALAGENDA-ORIGEM:hameko"));
}

#[test]
fn import_adds_one_file_per_uid_keeps_timezones_and_never_overwrites() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = calendar(tmp.path());
    write(tmp.path(), "already.ics", &event_ics("already", "X-KEEP:me\r\n"));
    let body = "BEGIN:VTIMEZONE\r\nTZID:Europe/Lisbon\r\nEND:VTIMEZONE\r\nBEGIN:VEVENT\r\nUID:n1\r\nDTSTART;TZID=Europe/Lisbon:20261201T090000\r\nSUMMARY:New\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:already\r\nDTSTART:20270101T090000Z\r\nSUMMARY:Different\r\nEND:VEVENT\r\nBEGIN:VTODO\r\nUID:t1\r\nSUMMARY:Todo\r\nEND:VTODO\r\nBEGIN:VEVENT\r\nSUMMARY:no uid\r\nDTSTART:20261201T090000Z\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:nostart\r\nSUMMARY:x\r\nEND:VEVENT\r\n";
    let report = cal.import_ics(&ics(body), Some("hameko")).expect("import");
    assert_eq!(report.skipped, ["already"]);
    assert_eq!(report.created.len(), 3, "{report:?}");
    assert!(report.warnings.iter().any(|w| w.contains("nostart")), "{:?}", report.warnings);
    assert!(read(tmp.path(), "already.ics").contains("X-KEEP:me"));
    let text = read(tmp.path(), "n1.ics");
    assert!(text.contains("TZID:Europe/Lisbon") && text.contains("X-LOCALAGENDA-ORIGEM:hameko"), "{text}");
    assert_eq!(cal.load(None).expect("load").items.len(), 4);
}

#[test]
fn export_writes_one_file_with_every_item_and_the_import_reads_it_back() {
    let tmp = tempfile::tempdir().expect("tmp");
    let (a, b) = (tmp.path().join("a"), tmp.path().join("b"));
    let (ca, cb) = (calendar(&a), calendar(&b));
    write(&a, "x.ics", &event_ics("x", "X-KEEP:1\r\n"));
    cb.save(&Item::Task(Task::new("y", "Task y"))).expect("save");
    let text = ca.export_ics(None).expect("export");
    assert!(text.contains("X-WR-CALNAME:Test") && text.contains("X-KEEP:1") && text.matches("BEGIN:VCALENDAR").count() == 1);
    let report = cb.import_ics(&text, None).expect("import");
    assert_eq!(report.created.len(), 1);
    assert_eq!(cb.load(None).expect("load").items.len(), 2);
}

#[test]
fn a_weekly_event_expands_in_its_zone_across_a_daylight_saving_change() {
    let zone = Zone::named("Europe/Lisbon").expect("zone");
    let mut e = Event::new(
        "w",
        "Weekly",
        When::Zoned { local: NaiveDate::from_ymd_opt(2026, 3, 23).expect("d").and_hms_opt(9, 0, 0).expect("t"), tzid: "Europe/Lisbon".into() },
    );
    e.recurrence = Some("FREQ=WEEKLY;COUNT=3".into());
    let x = expand(&e, utc(2026, 3, 1, 0), utc(2026, 5, 1, 0), zone);
    let starts: Vec<String> = x.occurrences.iter().map(|o| o.start.display(zone)).collect();
    // Lisbon changes to summer time on 2026-03-29: 09:00 stays 09:00 local (UTC+0 then UTC+1).
    assert_eq!(starts, ["2026-03-23T09:00:00+00:00", "2026-03-30T09:00:00+01:00", "2026-04-06T09:00:00+01:00"]);
}

#[test]
fn an_all_day_recurrence_keeps_its_dates_in_a_zone_with_daylight_saving() {
    let zone = Zone::named("America/New_York").expect("zone");
    let mut e = Event::new("d", "Birthday", When::Date(NaiveDate::from_ymd_opt(2026, 3, 1).expect("d")));
    e.recurrence = Some("FREQ=WEEKLY;COUNT=4".into());
    let x = expand(&e, utc(2026, 2, 1, 0), utc(2026, 6, 1, 0), zone);
    let days: Vec<String> = x.occurrences.iter().map(|o| o.start.display(zone)).collect();
    assert_eq!(days, ["2026-03-01", "2026-03-08", "2026-03-15", "2026-03-22"]);
    assert!(x.occurrences.iter().all(|o| o.all_day && o.end.display(zone) > o.start.display(zone)));
}

#[test]
fn exdates_are_skipped_and_a_runaway_rule_is_cut_by_the_limit() {
    let zone = Zone::UTC;
    let start = When::parse_input("2026-12-01T09:00", zone).expect("t");
    let mut e = Event::new("e", "Daily", start);
    e.recurrence = Some("FREQ=DAILY;COUNT=5".into());
    e.exdates = vec![When::parse_input("2026-12-03T09:00", zone).expect("t")];
    let x = expand(&e, utc(2026, 12, 1, 0), utc(2026, 12, 31, 0), zone);
    assert_eq!(x.occurrences.len(), 4);
    assert!(!x.truncated);
    let mut forever = Event::new("f", "Forever", When::parse_input("2026-12-01T09:00", zone).expect("t"));
    forever.recurrence = Some("FREQ=HOURLY".into());
    let x = expand(&forever, utc(2026, 12, 1, 0), utc(2027, 12, 1, 0), zone);
    assert!(x.truncated && x.occurrences.len() <= 1000, "{}", x.occurrences.len());
    let mut bad = Event::new("b", "Bad", When::parse_input("2026-12-05T09:00", zone).expect("t"));
    bad.recurrence = Some("FREQ=NEVER".into());
    let x = expand(&bad, utc(2026, 12, 1, 0), utc(2026, 12, 31, 0), zone);
    assert!(x.warning.is_some() && x.occurrences.len() == 1, "a bad rule still shows the event once");
}

#[test]
fn sub_hourly_rules_and_line_breaks_are_refused_and_far_queries_stay_cheap() {
    let zone = Zone::UTC;
    let start = When::parse_input("2026-12-01T09:00", zone).expect("t");
    for rule in ["FREQ=MINUTELY", "FREQ=SECONDLY;INTERVAL=5", "FREQ=DAILY\nRRULE:FREQ=MINUTELY", "FREQ=DAILY\r\nEXDATE:20261202T090000Z"] {
        let mut e = Event::new("m", "Busy", start.clone());
        e.recurrence = Some(rule.into());
        let x = expand(&e, utc(2026, 12, 1, 0), utc(2026, 12, 2, 0), zone);
        assert!(x.warning.is_some() && x.occurrences.len() == 1, "{rule:?} must be refused and the event shown once");
    }
    // A daily rule asked about a date thousands of years ahead: cut at the horizon, not walked.
    let mut daily = Event::new("d", "Daily", start);
    daily.recurrence = Some("FREQ=DAILY".into());
    let t0 = std::time::Instant::now();
    let x = expand(&daily, utc(9000, 1, 1, 0), utc(9000, 1, 8, 0), zone);
    assert!(x.truncated && x.occurrences.is_empty());
    assert!(t0.elapsed() < std::time::Duration::from_millis(50), "{:?}", t0.elapsed());
    // Inside the horizon it still answers.
    let x = expand(&daily, utc(2120, 1, 1, 0), utc(2120, 1, 8, 0), zone);
    assert_eq!(x.occurrences.len(), 7);
}

#[test]
fn free_slots_leave_out_busy_time_and_ignore_all_day_events() {
    let zone = Zone::UTC;
    let mk = |uid: &str, s: &str, e: &str| {
        let mut ev = Event::new(uid, uid, When::parse_input(s, zone).expect("t"));
        ev.end = When::parse_input(e, zone);
        Item::Event(ev)
    };
    let mut allday = Event::new("hol", "Holiday", When::parse_input("2026-12-02", zone).expect("d"));
    allday.end = None;
    let items = vec![
        mk("a", "2026-12-02T09:30", "2026-12-02T10:30"),
        mk("b", "2026-12-02T10:00", "2026-12-02T11:00"),
        mk("c", "2026-12-02T15:00", "2026-12-02T16:00"),
        Item::Event(allday),
    ];
    let day = NaiveDate::from_ymd_opt(2026, 12, 2).expect("d");
    let found = events_between(&items, utc(2026, 12, 2, 0), utc(2026, 12, 3, 0), zone);
    assert_eq!(found.occurrences.len(), 4);
    let slots =
        free_slots(&found.occurrences, day, NaiveTime::from_hms_opt(9, 0, 0).expect("t"), NaiveTime::from_hms_opt(17, 0, 0).expect("t"), 30, zone);
    let shown: Vec<String> = slots.iter().map(|s| format!("{}..{}", s.start.display(zone), s.end.display(zone))).collect();
    assert_eq!(
        shown,
        [
            "2026-12-02T09:00:00+00:00..2026-12-02T09:30:00+00:00",
            "2026-12-02T11:00:00+00:00..2026-12-02T15:00:00+00:00",
            "2026-12-02T16:00:00+00:00..2026-12-02T17:00:00+00:00"
        ]
    );
}

#[test]
fn tasks_list_open_ones_by_due_date_and_done_ones_only_on_request() {
    let mk = |uid: &str, due: Option<&str>, done: bool| {
        let mut t = Task::new(uid, uid);
        t.due = due.and_then(|d| When::parse_input(d, Zone::UTC));
        t.done = done;
        Item::Task(t)
    };
    let items = vec![
        mk("late", Some("2026-12-20"), false),
        mk("none", None, false),
        mk("soon", Some("2026-12-02"), false),
        mk("old", Some("2026-11-01"), true),
    ];
    let open: Vec<String> = tasks(&items, false, Zone::UTC).into_iter().map(|t| t.uid).collect();
    assert_eq!(open, ["soon", "late", "none"]);
    assert_eq!(tasks(&items, true, Zone::UTC).len(), 4);
}

#[test]
fn a_time_with_an_unknown_zone_name_is_read_as_the_users_wall_clock() {
    let zone = Zone::named("Asia/Tokyo").expect("zone");
    let w = When::Zoned {
        local: NaiveDate::from_ymd_opt(2026, 12, 1).expect("d").and_hms_opt(9, 0, 0).expect("t"),
        tzid: "W. Europe Standard Time".into(),
    };
    assert_eq!(w.instant(zone), utc(2026, 12, 1, 0), "09:00 in Tokyo is 00:00 UTC");
}
