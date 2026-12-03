//! Read-only calendars and subscriptions in the window: nothing in them can be changed by a drag,
//! an editor or a checkbox; the lock says why; subscribing by link lists a filled, locked calendar.

use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::NaiveDate;
use egui_kittest::kittest::{NodeT, Queryable};
use localagenda_core::{Calendar, Item, Zone};

use super::interact::{drag, y_at};
use super::{app_with, fixture, harness, shot};
use crate::dialogs::{self, Dialog, SubForm};
use crate::draft::EventForm;
use crate::range::View;
use crate::store::Store;
use crate::testutil::tempdir;

fn read_only_fixture(name: &str) -> std::path::PathBuf {
    let dir = fixture(name);
    Calendar::open(&dir).unwrap().set_read_only(true).unwrap();
    dir
}

fn planning_file(dir: &std::path::Path) -> String {
    std::fs::read_to_string(dir.join("planning.ics")).unwrap()
}

#[test]
fn a_drag_never_moves_an_event_of_a_read_only_calendar() {
    let dir = read_only_fixture("ro-drag");
    let before = planning_file(&dir);
    let mut app = app_with("ro-drag", &[&dir]);
    app.today = NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
    app.date = NaiveDate::from_ymd_opt(2026, 12, 4).unwrap();
    app.set_view(View::Day);
    let mut harness = harness(app, 1100.0, 700.0);
    harness.run_steps(3);
    let (x, y) = (700.0, y_at(&harness, 10.5));
    drag(&mut harness, egui::pos2(x, y), egui::pos2(x, y + 48.0));
    harness.state_mut().store.settle();
    assert_eq!(planning_file(&dir), before, "the file is untouched");
    assert!(harness.state().store.failure.is_none(), "nothing was even tried");
}

#[test]
fn an_item_of_a_read_only_calendar_opens_locked_with_the_reason() {
    let dir = read_only_fixture("ro-editor");
    let mut app = app_with("ro-editor", &[&dir]);
    let event = app
        .store
        .items(0)
        .iter()
        .find_map(|i| match i {
            Item::Event(e) if e.title == "Planning" => Some(e.clone()),
            _ => None,
        })
        .unwrap();
    app.dialog = Dialog::Event(Box::new(EventForm::from_event(0, &event, Zone::UTC)));
    let mut harness = harness(app, 900.0, 700.0);
    harness.run_steps(3);
    shot(&mut harness, "read-only-editor");
    assert!(harness.query_by_label_contains("Read-only: this calendar is marked read-only").is_some(), "the reason is shown");
    assert!(harness.get_by_label("Save").accesskit_node().is_disabled(), "Save is off");
    assert!(harness.query_by_label("Delete").is_none_or(|d| d.accesskit_node().is_disabled()), "Delete is off");
    // Cancel closes it; the file is as it was.
    let before = planning_file(&dir);
    harness.get_by_label("Cancel").click();
    harness.run_steps(2);
    harness.state_mut().store.settle();
    assert_eq!(planning_file(&dir), before);
}

#[test]
fn new_items_go_to_a_writable_calendar_and_none_is_offered_when_all_are_read_only() {
    let locked = read_only_fixture("ro-target-a");
    let open = fixture("ro-target-b");
    let mut app = app_with("ro-target", &[&locked, &open]);
    app.prefs.selected = Some(locked.clone());
    dialogs::new_event(&mut app);
    let Dialog::Event(form) = &app.dialog else { panic!("an editor opens") };
    assert_eq!(form.cal, 1, "the selected calendar is read-only: the item goes to the writable one");

    let mut only_locked = app_with("ro-target-only", &[&locked]);
    dialogs::new_task(&mut only_locked);
    assert!(matches!(only_locked.dialog, Dialog::None));
    assert!(only_locked.toast.as_ref().is_some_and(|t| t.text.contains("read-only")));
}

fn feed() -> String {
    "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:xmas\r\nDTSTART;VALUE=DATE:20261225\r\nSUMMARY:Christmas\r\nEND:VEVENT\r\n\
     BEGIN:VEVENT\r\nUID:ny\r\nDTSTART;VALUE=DATE:20270101\r\nSUMMARY:New Year\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        .to_string()
}

#[test]
fn subscribing_by_link_lists_a_locked_calendar_filled_from_the_link() {
    let folder = tempdir("ro-subscribe-folder");
    let mut app = app_with("ro-subscribe", &[]);
    let asked = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let seen = asked.clone();
    app.store = Store::with_fetcher(
        &egui::Context::default(),
        Arc::new(move |url: &str| {
            seen.lock().unwrap().push(url.to_string());
            Ok(feed())
        }),
    );
    let mut form = SubForm::new();
    form.url = "webcal://example.org/holidays.ics".into();
    form.name = "Holidays".into();
    form.folder = Some(folder.clone());
    app.dialog = Dialog::Subscribe(form);
    let mut harness = harness(app, 900.0, 700.0);
    harness.run_steps(2);
    harness.get_by_label("Subscribe").click();
    harness.run_steps(2);
    let end = Instant::now() + Duration::from_secs(20);
    while harness.state().store.items(0).len() < 2 && Instant::now() < end {
        harness.state_mut().store.settle();
        harness.state_mut().list_subscribed();
        harness.run_steps(1);
        std::thread::sleep(Duration::from_millis(20));
    }
    let app = harness.state();
    assert_eq!(app.prefs.calendars, std::slice::from_ref(&folder), "the new subscription is listed");
    assert_eq!(app.store.items(0).len(), 2, "the items came from the link");
    assert_eq!(asked.lock().unwrap().as_slice(), ["https://example.org/holidays.ics"], "fetched once, over https");
    assert!(app.is_read_only(0));
    let reason = crate::lock::reason(app, 0).unwrap();
    assert!(reason.contains("https://example.org/holidays.ics") && reason.contains("Last updated"), "{reason}");
    harness.run_steps(2);
    shot(&mut harness, "subscription-listed");
}

#[test]
fn a_bad_link_is_refused_in_the_dialog() {
    let folder = tempdir("ro-bad-link");
    let mut app = app_with("ro-bad-link", &[]);
    let mut form = SubForm::new();
    form.url = "http://example.org/holidays.ics".into();
    form.name = "Holidays".into();
    form.folder = Some(folder);
    app.dialog = Dialog::Subscribe(form);
    let mut harness = harness(app, 900.0, 700.0);
    harness.run_steps(2);
    harness.get_by_label("Subscribe").click();
    harness.run_steps(2);
    let Dialog::Subscribe(form) = &harness.state().dialog else { panic!("the dialog stays open") };
    assert!(form.bad_link);
    harness.get_by_label_contains("Plain http:// is refused");
}
