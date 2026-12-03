mod common;

use common::command;
use localagenda_core::Calendar;

fn run(cache: &std::path::Path, args: &[&str]) -> (bool, String, String) {
    let out = command(cache, args).output().expect("run the tool");
    (out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
}

#[test]
fn help_and_version_work_without_any_folder() {
    let tmp = tempfile::tempdir().expect("tmp");
    let (ok, out, _) = run(tmp.path(), &["--help"]);
    assert!(ok && out.contains("USAGE") && out.contains("mcp"));
    let (ok, out, _) = run(tmp.path(), &["--version"]);
    assert!(ok && out.starts_with("localagenda-cli "));
    let (ok, _, err) = run(tmp.path(), &["frobnicate"]);
    assert!(!ok && err.contains("unknown command"));
    let (ok, _, err) = run(tmp.path(), &["list"]);
    assert!(!ok && err.contains("--calendar"));
}

#[test]
fn add_list_export_import_and_conflicts_on_a_temporary_calendar() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cache = tmp.path().join("cache");
    let dir = tmp.path().join("cal");
    let other = tmp.path().join("other");
    Calendar::create(&dir, "Cal", None).expect("create");
    Calendar::create(&other, "Other", None).expect("create");
    let (d, o) = (dir.display().to_string(), other.display().to_string());

    let (ok, out, err) =
        run(&cache, &["add", "--calendar", &d, "--title", "Lunch", "--start", "2026-12-02T12:00", "--end", "2026-12-02T13:00", "--remind", "10"]);
    assert!(ok && out.contains("created event"), "{out} {err}");
    let (ok, out, err) = run(&cache, &["add", "--calendar", &d, "--task", "--title", "Call mom", "--due", "2026-12-05"]);
    assert!(ok && out.contains("created task"), "{out} {err}");

    let (ok, out, _) = run(&cache, &["list", "--calendar", &d, "--from", "2026-12-01", "--to", "2026-12-07"]);
    assert!(ok && out.contains("Lunch") && out.contains("2026-12-02T12:00:00-03:00"), "{out}");
    let (ok, out, _) = run(&cache, &["list", "--calendar", &d, "--tasks"]);
    assert!(ok && out.contains("Call mom"), "{out}");
    let (ok, out, _) = run(&cache, &["list", "--calendar", &d, "--from", "2026-12-01", "--json"]);
    assert!(ok && out.contains("\"events\""), "{out}");
    // The CLI does not mark a person's own additions with an origin.
    let items = Calendar::open(&dir).expect("open").load(None).expect("load").items;
    assert!(
        items.iter().all(|i| matches!(i, localagenda_core::Item::Event(e) if e.origin.is_none())
            || matches!(i, localagenda_core::Item::Task(t) if t.origin.is_none()))
    );

    let out_file = tmp.path().join("all.ics");
    let (ok, _, err) = run(&cache, &["export", "--calendar", &d, "--out", &out_file.display().to_string()]);
    assert!(ok, "{err}");
    let text = std::fs::read_to_string(&out_file).expect("exported");
    assert!(text.contains("SUMMARY:Lunch") && text.contains("SUMMARY:Call mom"));
    let (ok, out, err) = run(&cache, &["import", &out_file.display().to_string(), "--calendar", &o, "--origin", "hameko"]);
    assert!(ok && out.contains("imported 2 item"), "{out} {err}");
    let (ok, out, _) = run(&cache, &["import", &out_file.display().to_string(), "--calendar", &o]);
    assert!(ok && out.contains("skipped 2"), "importing twice adds nothing: {out}");
    assert!(
        std::fs::read_dir(&other)
            .expect("dir")
            .flatten()
            .any(|e| std::fs::read_to_string(e.path()).is_ok_and(|t| t.contains("X-LOCALAGENDA-ORIGEM:hameko")))
    );

    let id = std::fs::read_dir(&dir)
        .expect("dir")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .find(|n| n.ends_with(".ics"))
        .expect("an item");
    std::fs::copy(dir.join(&id), dir.join(id.replace(".ics", " (1).ics"))).expect("copy");
    let (ok, out, _) = run(&cache, &["conflicts", "--calendar", &d]);
    assert!(ok && out.contains("Generic") && out.contains(&id), "{out}");
    let (ok, out, _) = run(&cache, &["conflicts", "--calendar", &o]);
    assert!(ok && out.contains("no conflicts"));
}

#[test]
fn a_read_only_calendar_refuses_every_change_with_a_clear_error() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cache = tmp.path().join("cache");
    let dir = tmp.path().join("shared");
    let mut cal = Calendar::create(&dir, "Shared", None).expect("create");
    cal.set_read_only(true).expect("mark read-only");
    let d = dir.display().to_string();
    let (ok, _, err) = run(&cache, &["add", "--calendar", &d, "--title", "Lunch", "--start", "2026-12-02T12:00"]);
    assert!(!ok && err.contains("read-only") && err.contains("Shared"), "{err}");
    let feed = tmp.path().join("feed.ics");
    std::fs::write(
        &feed,
        "BEGIN:VCALENDAR
BEGIN:VEVENT
UID:x
DTSTART:20261202T120000Z
SUMMARY:X
END:VEVENT
END:VCALENDAR
",
    )
    .expect("feed");
    let (ok, _, err) = run(&cache, &["import", &feed.display().to_string(), "--calendar", &d]);
    assert!(!ok && err.contains("read-only"), "{err}");
    assert_eq!(std::fs::read_dir(&dir).expect("dir").flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".ics")).count(), 0);
    // Reading works as before.
    let (ok, _, err) = run(&cache, &["list", "--calendar", &d, "--from", "2026-12-01"]);
    assert!(ok, "{err}");
}
