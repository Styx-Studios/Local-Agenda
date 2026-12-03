//! File > Reminders: the next reminders come from the calendars, and switching a calendar to ring
//! makes its reminders alarms.

use chrono::{Duration, Utc};
use egui_kittest::kittest::Queryable;

use super::{app_with, harness};
use crate::testutil::tempdir;

/// A calendar with one event two days from now (the planner looks at the real clock) that reminds
/// 15 minutes before.
fn calendar_with_a_reminder(name: &str) -> std::path::PathBuf {
    let dir = tempdir(name);
    localagenda_core::Calendar::create(&dir, "Home", None).unwrap();
    let start = (Utc::now() + Duration::days(2)).format("%Y%m%dT%H%M00Z");
    let text = format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//EN\r\nBEGIN:VEVENT\r\nUID:vet\r\nDTSTAMP:20261201T000000Z\r\nDTSTART:{start}\r\nSUMMARY:Vet appointment\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT15M\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    );
    std::fs::write(dir.join("vet.ics"), text).unwrap();
    dir
}

#[test]
fn the_dialog_lists_the_next_reminder_and_the_ring_switch_makes_it_an_alarm() {
    let dir = calendar_with_a_reminder("reminders-dialog");
    let app = app_with("reminders-dialog", &[&dir]);
    let mut harness = harness(app, 900.0, 700.0);
    harness.get_by_label("File").click();
    harness.run();
    harness.get_by_label("Reminders...").click();
    harness.run();
    {
        let app = harness.state_mut();
        let (store, ring, lang, zone) = (&app.store, app.prefs.ring.clone(), app.prefs.language.clone(), app.zone);
        app.reminders.step(store, &ring, &lang, zone);
    }
    harness.run();
    harness.get_by_label_contains("Vet appointment");
    assert_eq!(harness.state().reminders.plan.len(), 1);
    assert!(!harness.state().reminders.plan[0].ring);

    harness.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Home").click();
    harness.run();
    assert_eq!(harness.state().prefs.ring, vec![dir.clone()], "the switch stores the folder");
    {
        let app = harness.state_mut();
        let (store, ring, lang, zone) = (&app.store, app.prefs.ring.clone(), app.prefs.language.clone(), app.zone);
        app.reminders.step(store, &ring, &lang, zone);
    }
    harness.run();
    assert!(harness.state().reminders.plan[0].ring, "a ringing calendar's reminder is an alarm");
    harness.get_by_label_contains("rings");

    harness.get_by_label("Close").click();
    harness.run();
    assert!(matches!(harness.state().dialog, crate::dialogs::Dialog::None));
}
