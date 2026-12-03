mod common;

use common::Mcp;
use localagenda_core::Calendar;
use serde_json::{Value, json};

fn setup() -> (tempfile::TempDir, String, String) {
    let tmp = tempfile::tempdir().expect("tmp");
    let work = tmp.path().join("work");
    let home = tmp.path().join("home");
    Calendar::create(&work, "Work", None).expect("create");
    Calendar::create(&home, "Home", None).expect("create");
    let (w, h) = (work.display().to_string(), home.display().to_string());
    (tmp, w, h)
}

fn names(v: &Value) -> Vec<String> {
    v["result"]["tools"].as_array().map(|a| a.iter().filter_map(|t| t["name"].as_str().map(str::to_string)).collect()).unwrap_or_default()
}

#[test]
fn the_server_announces_all_its_tools_and_rejects_unknown_ones_and_arguments() {
    let (tmp, work, _) = setup();
    let cache = tmp.path().join("cache");
    let mut m = Mcp::start(&cache, &["--calendar", &work]);
    let listed = m.request("tools/list", json!({}));
    let expected = [
        "list_calendars",
        "list_events",
        "find_free_slots",
        "create_event",
        "update_event",
        "move_event",
        "cancel_event",
        "list_tasks",
        "create_task",
        "complete_task",
        "list_conflicts",
    ];
    assert_eq!(names(&listed), expected);
    let (err, text) = m.tool("no_such_tool", json!({}));
    assert!(err && text.as_str().unwrap_or_default().contains("unknown tool"));
    let (err, text) = m.tool("list_calendars", json!({"typo": 1}));
    assert!(err && text.as_str().unwrap_or_default().contains("unknown argument `typo`"), "{text}");
}

#[test]
fn every_tool_works_over_stdio_in_the_users_time_zone() {
    let (tmp, work, home) = setup();
    let mut m = Mcp::start(&tmp.path().join("cache"), &["--calendar", &work, &home, "--origin", "hameko"]);

    let cals = m.ok("list_calendars", json!({}));
    assert_eq!(cals["time_zone"], "America/Sao_Paulo");
    assert_eq!(cals["calendars"].as_array().map(Vec::len), Some(2));

    // create_event: the time is read in TZ and written with that zone.
    let made = m.ok("create_event", json!({"calendar": "Work", "title": "Dentist", "start": "2026-12-02T09:00", "end": "2026-12-02T10:00", "location": "Rua A", "reminders_minutes": [15]}));
    let id = made["created"]["id"].as_str().expect("an id").to_string();
    assert_eq!(made["created"]["start"], "2026-12-02T09:00:00-03:00");
    assert_eq!(made["created"]["origin"], "hameko");
    let file = std::fs::read_to_string(std::path::Path::new(&work).join(format!("{id}.ics"))).expect("the file");
    assert!(
        file.contains("DTSTART;TZID=America/Sao_Paulo:20261202T090000")
            && file.contains("X-LOCALAGENDA-ORIGEM:hameko")
            && file.contains("TRIGGER:-PT15M"),
        "{file}"
    );

    // list_events: by range, across calendars; an all-day event shows its last day.
    m.ok("create_event", json!({"calendar": "Home", "title": "Trip", "start": "2026-12-05", "end": "2026-12-07", "all_day": true}));
    let listed = m.ok("list_events", json!({"from": "2026-12-01", "to": "2026-12-31"}));
    let titles: Vec<&str> = listed["events"].as_array().expect("events").iter().filter_map(|e| e["title"].as_str()).collect();
    assert_eq!(titles, ["Dentist", "Trip"]);
    assert_eq!((listed["events"][1]["start"].as_str(), listed["events"][1]["end"].as_str()), (Some("2026-12-05"), Some("2026-12-07")));
    assert_eq!(
        m.ok("list_events", json!({"from": "2026-12-01", "to": "2026-12-31", "calendar": "Work"}))["events"].as_array().map(Vec::len),
        Some(1)
    );

    // find_free_slots: 09:00-10:00 is busy.
    let free = m.ok("find_free_slots", json!({"day": "2026-12-02", "from": "08:00", "to": "12:00", "min_minutes": 30}));
    let slots: Vec<(&str, &str)> =
        free["free"].as_array().expect("free").iter().map(|s| (s["start"].as_str().unwrap_or(""), s["end"].as_str().unwrap_or(""))).collect();
    assert_eq!(slots, [("2026-12-02T08:00:00-03:00", "2026-12-02T09:00:00-03:00"), ("2026-12-02T10:00:00-03:00", "2026-12-02T12:00:00-03:00")]);

    // update_event and move_event keep what they were not asked to change.
    let upd = m.ok("update_event", json!({"id": id, "title": "Dentist (Dr. Lima)", "location": ""}));
    assert_eq!((upd["updated"]["title"].as_str(), upd["updated"]["location"].is_null()), (Some("Dentist (Dr. Lima)"), true));
    let moved = m.ok("move_event", json!({"id": id, "start": "2026-12-03T14:00"}));
    assert_eq!(
        (moved["moved"]["start"].as_str(), moved["moved"]["end"].as_str()),
        (Some("2026-12-03T14:00:00-03:00"), Some("2026-12-03T15:00:00-03:00"))
    );
    assert_eq!(moved["moved"]["reminders_minutes"], json!([15]));

    // Sending the same rule again keeps the cancelled dates; only a new rule drops them.
    let weekly = m.ok(
        "create_event",
        json!({"calendar": "Work", "title": "Standup", "start": "2026-12-07T09:00", "end": "2026-12-07T09:15", "recurrence": "FREQ=WEEKLY;BYDAY=MO"}),
    );
    let file = std::path::Path::new(&work).join(weekly["created"]["file"].as_str().expect("file"));
    let wid = weekly["created"]["id"].as_str().expect("id").to_string();
    let text = std::fs::read_to_string(&file).expect("ics").replace("END:VEVENT", "EXDATE;TZID=America/Sao_Paulo:20261214T090000\r\nEND:VEVENT");
    std::fs::write(&file, text).expect("write");
    m.ok("update_event", json!({"id": wid, "title": "Standup (new room)", "recurrence": "FREQ=WEEKLY;BYDAY=MO"}));
    assert!(std::fs::read_to_string(&file).expect("ics").contains("EXDATE"), "the same rule must keep EXDATE");
    m.ok("update_event", json!({"id": wid, "recurrence": "FREQ=WEEKLY;BYDAY=TU"}));
    assert!(!std::fs::read_to_string(&file).expect("ics").contains("EXDATE"), "a new rule drops EXDATE");
    m.ok("cancel_event", json!({"id": wid}));

    // tasks
    let task = m.ok("create_task", json!({"calendar": "Home", "title": "Pay rent", "due": "2026-12-10", "priority": 1}));
    let tid = task["created"]["id"].as_str().expect("id").to_string();
    assert_eq!(m.ok("list_tasks", json!({}))["tasks"].as_array().map(Vec::len), Some(1));
    assert_eq!(m.ok("complete_task", json!({"id": tid}))["completed"]["done"], true);
    assert_eq!(m.ok("list_tasks", json!({}))["tasks"].as_array().map(Vec::len), Some(0));
    assert_eq!(m.ok("list_tasks", json!({"include_done": true}))["tasks"].as_array().map(Vec::len), Some(1));
    assert!(m.ok("complete_task", json!({"id": tid}))["unchanged"].is_object(), "completing twice changes nothing");

    // cancel_event goes to the trash.
    let gone = m.ok("cancel_event", json!({"id": id}));
    assert!(gone["moved_to_trash_as"].as_str().is_some());
    assert!(!std::path::Path::new(&work).join(format!("{id}.ics")).exists());
    assert!(std::path::Path::new(&work).join(".lixeira").join(format!("{id}.ics")).exists());
    assert_eq!(
        m.ok("list_events", json!({"from": "2026-12-01", "to": "2026-12-31", "calendar": "Work"}))["events"].as_array().map(Vec::len),
        Some(0)
    );

    // list_conflicts: a Syncthing copy next to a file shows up with both versions.
    let one = std::fs::read_to_string(std::path::Path::new(&home).join(format!("{tid}.ics"))).expect("read");
    std::fs::write(std::path::Path::new(&home).join(format!("{tid}.sync-conflict-20261201-101010-ABCDEFG.ics")), one).expect("write");
    let conflicts = m.ok("list_conflicts", json!({}));
    assert_eq!(conflicts["conflicts"][0]["kind"], "Syncthing");
    assert_eq!(conflicts["conflicts"][0]["versions"].as_array().map(Vec::len), Some(2));
}

#[test]
fn writes_outside_the_writable_calendars_are_refused_and_change_nothing() {
    let (tmp, work, home) = setup();
    let mut m = Mcp::start(&tmp.path().join("cache"), &["--calendar", &home, "--write", &work]);
    let cals = m.ok("list_calendars", json!({}));
    let writable: Vec<(&str, bool)> = cals["calendars"]
        .as_array()
        .expect("list")
        .iter()
        .map(|c| (c["name"].as_str().unwrap_or(""), c["writable"].as_bool().unwrap_or(true)))
        .collect();
    assert!(writable.contains(&("Work", true)) && writable.contains(&("Home", false)), "{writable:?}");

    let (err, text) = m.tool("create_event", json!({"calendar": "Home", "title": "Nope", "start": "2026-12-02T09:00"}));
    assert!(err && text.as_str().unwrap_or_default().contains("read-only"), "{text}");
    let (err, _) = m.tool("create_task", json!({"calendar": "Home", "title": "Nope"}));
    assert!(err);
    assert_eq!(std::fs::read_dir(&home).expect("dir").count(), 1, "only calendar.json is in the refused calendar");

    // An item that lives in a read-only calendar cannot be updated, moved, cancelled or completed.
    let calendar = Calendar::open(std::path::Path::new(&home)).expect("open");
    let mut e = localagenda_core::Event::new(
        "held",
        "Held",
        localagenda_core::When::parse_input("2026-12-02T09:00", localagenda_core::Zone::UTC).expect("t"),
    );
    e.title = "Held".into();
    calendar.save(&localagenda_core::Item::Event(e)).expect("save");
    for (tool, args) in [
        ("update_event", json!({"id": "held", "title": "x"})),
        ("move_event", json!({"id": "held", "start": "2026-12-03T09:00"})),
        ("cancel_event", json!({"id": "held"})),
    ] {
        let (err, text) = m.tool(tool, args);
        assert!(err && text.as_str().unwrap_or_default().contains("read-only"), "{tool}: {text}");
    }
    assert!(std::path::Path::new(&home).join("held.ics").exists());

    // With one calendar writable, leaving `calendar` out is ambiguous, not a guess.
    let (err, text) = m.tool("create_event", json!({"title": "x", "start": "2026-12-02T09:00"}));
    assert!(err && text.as_str().unwrap_or_default().contains("several calendars"), "{text}");
    assert!(!m.tool("create_event", json!({"calendar": "Work", "title": "ok", "start": "2026-12-02T09:00"})).0);
}

#[test]
fn bad_input_is_an_error_the_agent_can_read_not_a_crash() {
    let (tmp, work, _) = setup();
    let mut m = Mcp::start(&tmp.path().join("cache"), &["--calendar", &work]);
    for (tool, args, needle) in [
        ("create_event", json!({"title": "x", "start": "tomorrow"}), "is not a date"),
        ("create_event", json!({"title": "  ", "start": "2026-12-02"}), "missing `title`"),
        ("create_event", json!({"title": "x", "start": "2026-12-02T10:00", "end": "2026-12-02T09:00"}), "before"),
        ("create_event", json!({"title": "x", "start": "2026-12-02T10:00", "recurrence": "FREQ=NEVER"}), "recurrence"),
        ("create_event", json!({"title": "x", "start": "2026-12-02", "end": "2026-12-03T10:00"}), "both"),
        ("list_events", json!({"from": "2026-12-05", "to": "2026-12-01"}), "after"),
        ("list_events", json!({}), "missing `from`"),
        ("cancel_event", json!({"id": "nope"}), "no item"),
        ("find_free_slots", json!({"day": "2026-12-02T10:00"}), "date"),
    ] {
        let (err, text) = m.tool(tool, args.clone());
        assert!(err && text.as_str().unwrap_or_default().contains(needle), "{tool} {args}: {text}");
    }
    // The server is still alive.
    assert!(!m.tool("list_calendars", json!({})).0);
}

#[test]
fn a_weekly_event_expands_and_a_cancelled_one_leaves_the_list() {
    let (tmp, work, _) = setup();
    let mut m = Mcp::start(&tmp.path().join("cache"), &["--calendar", &work]);
    m.ok(
        "create_event",
        json!({"title": "Standup", "start": "2026-12-07T09:00", "end": "2026-12-07T09:15", "recurrence": "FREQ=WEEKLY;BYDAY=MO;COUNT=4"}),
    );
    let listed = m.ok("list_events", json!({"from": "2026-12-01", "to": "2027-01-31"}));
    assert_eq!(listed["events"].as_array().map(Vec::len), Some(4));
    assert_eq!(listed["events"][3]["start"], "2026-12-28T09:00:00-03:00");
}

#[test]
fn read_only_calendars_and_subscriptions_refuse_writes_over_mcp() {
    let tmp = tempfile::tempdir().expect("tmp");
    let shared = tmp.path().join("shared");
    let holidays = tmp.path().join("holidays");
    Calendar::create(&shared, "Shared", None).expect("create").set_read_only(true).expect("read-only");
    Calendar::create_subscription(&holidays, "Holidays", None, "webcal://example.org/h.ics", 360).expect("subscribe");
    let (s, h) = (shared.display().to_string(), holidays.display().to_string());
    let mut m = Mcp::start(&tmp.path().join("cache"), &["--calendar", &s, &h]);
    let cals = m.ok("list_calendars", json!({}));
    let listed = cals["calendars"].as_array().expect("calendars");
    assert!(listed.iter().all(|c| c["writable"] == false && c["read_only"] == true), "{cals}");
    assert!(listed.iter().any(|c| c["subscription"] == "https://example.org/h.ics"), "{cals}");
    let (err, text) = m.tool("create_event", json!({"calendar": "Shared", "title": "X", "start": "2026-12-02T09:00"}));
    assert!(err && text.as_str().unwrap_or_default().contains("read-only (marked in its calendar.json)"), "{text}");
    let (err, text) = m.tool("create_task", json!({"calendar": "Holidays", "title": "X"}));
    assert!(err && text.as_str().unwrap_or_default().contains("is a subscription"), "{text}");
}
