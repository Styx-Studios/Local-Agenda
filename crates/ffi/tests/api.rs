//! The bridge API over a Rust-side implementation of the folder callback (the core's `MemDir`
//! behind the trait), the way Kotlin will drive it over SAF.

use std::io;
use std::sync::Arc;

use localagenda_core::{Dir, DirEntry, MemDir};
use localagenda_ffi::{
    AgendaCalendar, AgendaError, ConflictKindRec, DirCallback, DirEntryRec, DirError, EventRec, ItemRec, TaskRec, is_known_zone, max_ics_bytes,
    new_uid, subscription_url,
};

/// A callback over a shared `MemDir`; the test keeps a handle to poke at files like a sync tool.
struct MemCb(Arc<MemDir>);

fn err(e: io::Error) -> DirError {
    let reason = e.to_string();
    match e.kind() {
        io::ErrorKind::NotFound => DirError::NotFound { reason },
        io::ErrorKind::InvalidInput => DirError::InvalidInput { reason },
        _ => DirError::Other { reason },
    }
}

fn rec(e: DirEntry) -> DirEntryRec {
    DirEntryRec { name: e.name, is_dir: e.is_dir, size: e.size, modified_secs: e.modified_secs, modified_nanos: e.modified_nanos }
}

impl DirCallback for MemCb {
    fn list(&self, sub: Option<String>) -> Result<Vec<DirEntryRec>, DirError> {
        Ok(self.0.list(sub.as_deref()).map_err(err)?.into_iter().map(rec).collect())
    }
    fn stat(&self, sub: Option<String>, name: String) -> Result<Option<DirEntryRec>, DirError> {
        Ok(self.0.stat(sub.as_deref(), &name).map_err(err)?.map(rec))
    }
    fn read(&self, sub: Option<String>, name: String) -> Result<Vec<u8>, DirError> {
        self.0.read(sub.as_deref(), &name).map_err(err)
    }
    fn write(&self, sub: Option<String>, name: String, bytes: Vec<u8>) -> Result<(), DirError> {
        self.0.write(sub.as_deref(), &name, &bytes).map_err(err)
    }
    fn rename(&self, from_sub: Option<String>, from: String, to_sub: Option<String>, to: String) -> Result<(), DirError> {
        self.0.rename(from_sub.as_deref(), &from, to_sub.as_deref(), &to).map_err(err)
    }
    fn copy(&self, from_sub: Option<String>, from: String, to_sub: Option<String>, to: String) -> Result<(), DirError> {
        self.0.copy(from_sub.as_deref(), &from, to_sub.as_deref(), &to).map_err(err)
    }
    fn remove(&self, sub: Option<String>, name: String) -> Result<(), DirError> {
        self.0.remove(sub.as_deref(), &name).map_err(err)
    }
    fn create_dir(&self, sub: String) -> Result<(), DirError> {
        self.0.create_dir(&sub).map_err(err)
    }
}

/// A callback whose every call fails with `error`.
struct Broken(DirError);

impl DirCallback for Broken {
    fn list(&self, _: Option<String>) -> Result<Vec<DirEntryRec>, DirError> {
        Err(self.0.clone())
    }
    fn stat(&self, _: Option<String>, _: String) -> Result<Option<DirEntryRec>, DirError> {
        Err(self.0.clone())
    }
    fn read(&self, _: Option<String>, _: String) -> Result<Vec<u8>, DirError> {
        Err(self.0.clone())
    }
    fn write(&self, _: Option<String>, _: String, _: Vec<u8>) -> Result<(), DirError> {
        Err(self.0.clone())
    }
    fn rename(&self, _: Option<String>, _: String, _: Option<String>, _: String) -> Result<(), DirError> {
        Err(self.0.clone())
    }
    fn copy(&self, _: Option<String>, _: String, _: Option<String>, _: String) -> Result<(), DirError> {
        Err(self.0.clone())
    }
    fn remove(&self, _: Option<String>, _: String) -> Result<(), DirError> {
        Err(self.0.clone())
    }
    fn create_dir(&self, _: String) -> Result<(), DirError> {
        Err(self.0.clone())
    }
}

fn fresh() -> (Arc<MemDir>, Arc<AgendaCalendar>) {
    let mem = Arc::new(MemDir::new());
    let cal = AgendaCalendar::create(Arc::new(MemCb(mem.clone())), "tree/Work".into(), "Work".into(), Some("#336699".into()), None).expect("create");
    (mem, cal)
}

fn event(title: &str, start: &str) -> EventRec {
    EventRec {
        uid: String::new(),
        file: None,
        title: title.into(),
        start: start.into(),
        end: None,
        location: None,
        notes: None,
        recurrence: None,
        exdates: vec![],
        reminders: vec![],
        cancelled: false,
        origin: None,
        sequence: 0,
        last_modified: None,
    }
}

fn task(title: &str) -> TaskRec {
    TaskRec {
        uid: String::new(),
        file: None,
        title: title.into(),
        notes: None,
        start: None,
        due: None,
        done: false,
        completed_at: None,
        priority: None,
        recurrence: None,
        reminders: vec![],
        origin: None,
        sequence: 0,
        last_modified: None,
    }
}

const SP: &str = "America/Sao_Paulo";

#[test]
fn create_writes_calendar_json_and_open_reads_it_back() {
    let (mem, cal) = fresh();
    let info = cal.info();
    assert_eq!((info.name.as_str(), info.color.as_deref()), ("Work", Some("#336699")));
    assert!(!info.id.is_empty());
    assert!(mem.exists(None, "calendar.json").expect("exists"));
    let reopened = AgendaCalendar::open(Arc::new(MemCb(mem)), "tree/Whatever".into(), None).expect("open");
    assert_eq!(reopened.info(), info, "calendar.json wins over the label");
    let renamed = reopened.set_info("Home".into(), None).expect("rename");
    assert_eq!((renamed.name.as_str(), renamed.color), ("Home", None));
}

#[test]
fn open_without_calendar_json_names_it_after_the_last_label_segment() {
    let cal = AgendaCalendar::open(Arc::new(MemCb(Arc::new(MemDir::new()))), "primary%3AAgenda/Family".into(), None).expect("open");
    assert_eq!(cal.info().name, "Family");
}

#[test]
fn save_event_load_and_expand_with_times_kept_as_written() {
    let (_mem, cal) = fresh();
    let mut ev = event("Standup", &format!("2026-12-01T09:00:00[{SP}]"));
    ev.end = Some(format!("2026-12-01T09:30:00[{SP}]"));
    ev.recurrence = Some("FREQ=DAILY;COUNT=3".into());
    ev.reminders = vec![10, 0];
    let saved = cal.save_event(ev).expect("save");
    assert!(!saved.uid.is_empty(), "a new event gets a uid");
    assert!(saved.file.as_deref().is_some_and(|f| f.ends_with(".ics")));
    assert_eq!(saved.start, format!("2026-12-01T09:00:00[{SP}]"), "the zone survives");
    assert_eq!(saved.reminders, vec![10, 0]);

    let loaded = cal.load().expect("load");
    assert_eq!(loaded.items.len(), 1);
    assert!(loaded.warnings.is_empty() && loaded.conflicts.is_empty());
    assert!(matches!(&loaded.items[0], ItemRec::Event { event } if *event == saved));

    let found = cal.events_between("2026-12-01T00:00:00Z".into(), "2026-12-10T00:00:00Z".into(), SP.into()).expect("range");
    assert_eq!(found.occurrences.len(), 3);
    assert!(!found.truncated && found.warning.is_none());
    let first = &found.occurrences[0];
    // 09:00 in Sao Paulo (UTC-3) is 12:00Z.
    assert_eq!(first.start, "2026-12-01T12:00:00Z");
    assert_eq!(first.start_ms, 1_796_126_400_000);
    assert_eq!(first.end_ms - first.start_ms, 30 * 60 * 1000);
    assert!(first.recurring && !first.all_day);
}

#[test]
fn all_day_events_and_tasks() {
    let (_mem, cal) = fresh();
    cal.save_event(event("Holiday", "2026-12-25")).expect("save");
    let found = cal.events_between("2026-12-24T00:00:00Z".into(), "2026-12-27T00:00:00Z".into(), SP.into()).expect("range");
    assert_eq!(found.occurrences.len(), 1);
    assert!(found.occurrences[0].all_day);
    assert_eq!(found.occurrences[0].start, "2026-12-25");

    let mut done = task("Old");
    done.done = true;
    let mut due = task("Pay rent");
    due.due = Some("2026-12-05".into());
    due.priority = Some(1);
    cal.save_task(done).expect("save");
    let saved = cal.save_task(due).expect("save");
    assert_eq!((saved.due.as_deref(), saved.priority), (Some("2026-12-05"), Some(1)));
    assert_eq!(cal.tasks(false, SP.into()).expect("tasks").len(), 1);
    let all = cal.tasks(true, SP.into()).expect("tasks");
    assert_eq!(all.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Pay rent", "Old"]);
}

#[test]
fn queries_see_changes_made_through_the_bridge_and_by_a_sync_tool() {
    let (mem, cal) = fresh();
    let (from, to) = ("2026-12-01T00:00:00Z".to_string(), "2026-12-31T00:00:00Z".to_string());
    assert!(cal.events_between(from.clone(), to.clone(), SP.into()).expect("range").occurrences.is_empty());
    cal.save_event(event("A", "2026-12-02T10:00:00Z")).expect("save");
    assert_eq!(cal.events_between(from.clone(), to.clone(), SP.into()).expect("range").occurrences.len(), 1);
    // A file that arrives from outside shows after the next `load`.
    let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:ext\r\nDTSTAMP:20261201T000000Z\r\nDTSTART:20261203T100000Z\r\nSUMMARY:B\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    mem.write(None, "ext.ics", ics.as_bytes()).expect("write");
    assert_eq!(cal.load().expect("load").items.len(), 2);
    assert_eq!(cal.events_between(from, to, SP.into()).expect("range").occurrences.len(), 2);
}

#[test]
fn trash_list_restore_and_empty() {
    let (mem, cal) = fresh();
    let file = cal.save_event(event("Gone", "2026-12-02T10:00:00Z")).expect("save").file.expect("file");
    let in_trash = cal.trash(file.clone()).expect("trash");
    assert!(!mem.exists(None, &file).expect("exists"));
    assert!(cal.load().expect("load").items.is_empty());
    let listed = cal.list_trash().expect("list");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].file, in_trash);
    assert!(matches!(&listed[0].item, Some(ItemRec::Event { event }) if event.title == "Gone"));
    assert_eq!(cal.restore(in_trash).expect("restore"), file);
    assert_eq!(cal.load().expect("load").items.len(), 1);
    cal.trash(file).expect("trash again");
    assert_eq!(cal.empty_trash().expect("empty"), 1);
    assert!(cal.list_trash().expect("list").is_empty());
}

#[test]
fn trashing_a_missing_file_is_not_found_and_a_bad_name_is_invalid() {
    let (_mem, cal) = fresh();
    assert!(matches!(cal.trash("nope.ics".into()), Err(AgendaError::NotFound { .. })));
    assert!(matches!(cal.trash("../x.ics".into()), Err(AgendaError::Invalid { .. })));
    assert!(cal.list_trash().expect("no trash yet").is_empty());
}

fn ics(uid: &str, sequence: u32, title: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261201T000000Z\r\nDTSTART:20261203T100000Z\r\nSEQUENCE:{sequence}\r\nSUMMARY:{title}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    )
}

#[test]
fn conflicts_are_listed_and_resolved_keeping_one_version() {
    let (mem, cal) = fresh();
    mem.write(None, "a.ics", ics("a", 1, "mine").as_bytes()).expect("write");
    mem.write(None, "a.sync-conflict-20261201-101010-ABCDEFG.ics", ics("a", 2, "theirs").as_bytes()).expect("write");
    let loaded = cal.load().expect("load");
    assert_eq!(loaded.items.len(), 1);
    assert_eq!(loaded.conflicts.len(), 1);
    let c = cal.conflicts().expect("conflicts").remove(0);
    assert_eq!((c.kind, c.versions.len()), (ConflictKindRec::Syncthing, 2));
    assert_eq!(c.suggested, "a.sync-conflict-20261201-101010-ABCDEFG.ics");

    assert!(matches!(cal.resolve_conflict("a".into(), "zzz.ics".into()), Err(AgendaError::NotFound { .. })));
    cal.resolve_conflict("a".into(), c.suggested).expect("resolve");
    assert!(cal.conflicts().expect("conflicts").is_empty());
    let items = cal.load().expect("load").items;
    assert!(matches!(&items[0], ItemRec::Event { event } if event.title == "theirs"));
    assert_eq!(cal.list_trash().expect("trash").len(), 2, "the copy and the replaced original are kept in the trash");
}

#[test]
fn import_and_export_ics() {
    let (_mem, cal) = fresh();
    let report = cal.import_ics(ics("imp", 0, "Imported"), Some("Hameko".into())).expect("import");
    assert_eq!((report.created.len(), report.skipped.len()), (1, 0));
    let again = cal.import_ics(ics("imp", 0, "Imported"), None).expect("import");
    assert_eq!((again.created.len(), again.skipped.as_slice()), (0, ["imp".to_string()].as_slice()));
    let items = cal.load().expect("load").items;
    assert!(matches!(&items[0], ItemRec::Event { event } if event.origin.as_deref() == Some("Hameko")));
    let text = cal.export_ics(None).expect("export");
    assert!(text.contains("SUMMARY:Imported") && text.contains("X-WR-CALNAME:Work"));
    let one = cal.export_ics(Some(vec![report.created[0].clone()])).expect("export one");
    assert!(one.contains("UID:imp"));
}

#[test]
fn free_slots_around_a_meeting() {
    let (_mem, cal) = fresh();
    let mut ev = event("Meeting", &format!("2026-12-01T10:00:00[{SP}]"));
    ev.end = Some(format!("2026-12-01T11:00:00[{SP}]"));
    cal.save_event(ev).expect("save");
    let slots = cal.free_slots("2026-12-01".into(), "09:00".into(), "12:00".into(), 30, SP.into()).expect("slots");
    assert_eq!(slots.len(), 2);
    assert_eq!(slots[0].start, "2026-12-01T09:00:00[America/Sao_Paulo]");
    assert_eq!(slots[0].end, "2026-12-01T10:00:00[America/Sao_Paulo]");
    assert_eq!(slots[1].start, "2026-12-01T11:00:00[America/Sao_Paulo]");
    assert!(matches!(cal.free_slots("2026-12-01T09:00:00".into(), "09:00".into(), "12:00".into(), 30, SP.into()), Err(AgendaError::Invalid { .. })));
}

#[test]
fn bad_input_is_an_error_not_a_panic() {
    let (_mem, cal) = fresh();
    assert!(matches!(cal.save_event(event("x", "next tuesday")), Err(AgendaError::Invalid { .. })));
    assert!(matches!(cal.events_between("2026-12-01".into(), "2026-12-02".into(), "Mars/Base".into()), Err(AgendaError::Invalid { .. })));
    assert!(matches!(cal.tasks(true, "".into()), Err(AgendaError::Invalid { .. })));
    assert!(is_known_zone(SP.into()) && !is_known_zone("Mars/Base".into()));
    assert_ne!(new_uid(), new_uid());
}

#[test]
fn foreign_errors_keep_their_kind() {
    let not_found =
        AgendaCalendar::open(Arc::new(Broken(DirError::NotFound { reason: "gone".into() })), "x/Cal".into(), None).expect("open reads leniently");
    assert!(matches!(not_found.load(), Err(AgendaError::NotFound { .. })));
    let other = AgendaCalendar::open(Arc::new(Broken(DirError::Other { reason: "disk on fire".into() })), "x/Cal".into(), None).expect("open");
    assert!(matches!(other.load(), Err(AgendaError::Io { reason }) if reason.contains("disk on fire")));
    assert!(matches!(other.save_event(event("x", "2026-12-01")), Err(AgendaError::Io { .. })));
    let invalid = AgendaCalendar::create(Arc::new(Broken(DirError::InvalidInput { reason: "bad name".into() })), "x".into(), "n".into(), None, None);
    assert!(matches!(invalid, Err(AgendaError::Invalid { .. })));
}

#[test]
fn the_index_is_written_and_a_failed_save_is_a_warning() {
    let tmp = std::env::temp_dir().join(format!("localagenda-ffi-{}", new_uid()));
    let index = tmp.join("idx.json");
    let mem = Arc::new(MemDir::new());
    let cal =
        AgendaCalendar::create(Arc::new(MemCb(mem.clone())), "x/Cal".into(), "Cal".into(), None, Some(index.display().to_string())).expect("create");
    cal.save_event(event("A", "2026-12-02T10:00:00Z")).expect("save");
    assert!(cal.load().expect("load").warnings.is_empty());
    assert!(index.exists(), "the index lands where the host said");
    std::fs::remove_dir_all(&tmp).expect("cleanup");
    // The index path's parent is a file now: saving it fails, and that is reported, not hidden.
    let blocker = std::env::temp_dir().join(format!("localagenda-ffi-blocker-{}", new_uid()));
    std::fs::write(&blocker, b"x").expect("blocker");
    let bad = AgendaCalendar::create(Arc::new(MemCb(mem)), "x/Cal".into(), "Cal".into(), None, Some(blocker.join("idx.json").display().to_string()))
        .expect("create");
    let loaded = bad.load().expect("load still works");
    assert_eq!(loaded.items.len(), 1);
    assert!(loaded.warnings.iter().any(|w| w.file == "index"), "{:?}", loaded.warnings);
    std::fs::remove_file(&blocker).expect("cleanup");
}

#[test]
fn a_subscription_over_the_callback_is_filled_kept_on_failure_and_read_only() {
    let mem = Arc::new(MemDir::new());
    let cal = AgendaCalendar::create_subscription(
        Arc::new(MemCb(mem.clone())),
        "holidays".into(),
        "Holidays".into(),
        None,
        "webcal://example.org/h.ics".into(),
        360,
        None,
    )
    .expect("subscribe");
    let info = cal.info();
    assert!(info.read_only);
    assert_eq!((info.subscription_url.as_deref(), info.refresh_minutes), (Some("https://example.org/h.ics"), 360));
    assert!(cal.refresh_due(1_796_000_000));
    let feed = "BEGIN:VCALENDAR
BEGIN:VEVENT
UID:x
DTSTART;VALUE=DATE:20261225
SUMMARY:Christmas
END:VEVENT
END:VCALENDAR
";
    let report = cal.apply_subscription(feed.into(), 1_796_000_000).expect("refresh");
    assert_eq!(report.written, ["x.ics"]);
    assert_eq!(cal.load().expect("load").items.len(), 1);
    assert!(matches!(cal.apply_subscription("<html>".into(), 1_796_000_100), Err(AgendaError::Invalid { .. })));
    cal.subscription_failed("offline".into(), 1_796_000_100).expect("note");
    let status = cal.subscription_status();
    assert_eq!((status.last_success, status.last_error.as_deref()), (Some(1_796_000_000), Some("offline")));
    assert_eq!(cal.load().expect("load").items.len(), 1, "the last good copy stays");
    assert!(matches!(cal.trash("x.ics".into()), Err(AgendaError::Refused { .. })));
    assert!(matches!(cal.set_read_only(false), Err(AgendaError::Refused { .. })));
}

#[test]
fn a_read_only_calendar_refuses_saves_over_the_callback() {
    let mem = Arc::new(MemDir::new());
    let cal = AgendaCalendar::create(Arc::new(MemCb(mem)), "shared".into(), "Shared".into(), None, None).expect("create");
    assert!(cal.set_read_only(true).expect("mark").read_only);
    let task = task("X");
    assert!(matches!(cal.save_task(task), Err(AgendaError::Refused { .. })));
    assert!(!cal.set_read_only(false).expect("unmark").read_only);
}

#[test]
fn links_are_checked_the_same_way_as_on_the_desktop() {
    assert_eq!(subscription_url("webcal://example.org/a.ics".into()).expect("ok"), "https://example.org/a.ics");
    assert!(matches!(subscription_url("http://example.org/a.ics".into()), Err(AgendaError::Invalid { .. })));
    assert_eq!(max_ics_bytes(), 8 * 1024 * 1024);
}
