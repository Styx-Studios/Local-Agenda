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

/// An app whose old agent (0.9 or older) is being stopped; `running` says whether it still holds
/// its lock.
fn stopping_an_old_agent(name: &str, running: std::sync::Arc<std::sync::atomic::AtomicBool>) -> crate::app::LocalApp {
    use std::sync::atomic::Ordering;
    let mut app = app_with(name, &[]);
    app.prefs.background = true;
    app.save_prefs();
    let start = std::time::Instant::now() - std::time::Duration::from_secs(2);
    app.old_agent = Some(crate::remind::restart::OldAgent::new(start, Box::new(move || running.load(Ordering::Relaxed))));
    app
}

fn on_disk(app: &crate::app::LocalApp) -> bool {
    crate::prefs::Prefs::load_from(app.prefs_file.as_ref().unwrap()).background
}

#[test]
fn an_old_agent_reads_the_background_off_until_it_goes_and_then_the_new_one_starts() {
    use crate::remind::autostart::Switch;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    let running = Arc::new(AtomicBool::new(true));
    let mut app = stopping_an_old_agent("old-agent-goes", running.clone());
    app.step_old_agent(false);
    app.save_prefs();
    assert!(!on_disk(&app), "the old agent quits only when the file says off");
    assert!(app.prefs.background, "the window still shows the user's choice");
    // A save for another reason (the window moved) keeps the file off.
    app.prefs.week_starts_sunday = true;
    app.save_prefs();
    assert!(!on_disk(&app));

    running.store(false, Ordering::Relaxed);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    app.step_old_agent(false);
    app.save_prefs();
    assert!(app.old_agent.is_none());
    assert!(on_disk(&app), "back on once it has gone");
    assert_eq!(app.background, Switch::Record { autostart: true, starts: 1 }, "and this version's agent started");
}

#[test]
fn closing_the_window_while_an_old_agent_stops_writes_the_background_back() {
    use crate::remind::autostart::Switch;
    let running = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let mut app = stopping_an_old_agent("old-agent-close", running);
    app.save_prefs();
    assert!(!on_disk(&app));
    app.step_old_agent(true);
    app.save_prefs();
    assert!(on_disk(&app), "a window closed mid-way leaves the background as the user had it");
    assert_eq!(app.background, Switch::Record { autostart: false, starts: 0 });
}

#[test]
fn switching_the_background_off_while_an_old_agent_stops_is_kept() {
    use crate::remind::autostart::Switch;
    use std::sync::atomic::{AtomicBool, Ordering};
    let running = std::sync::Arc::new(AtomicBool::new(true));
    let mut app = stopping_an_old_agent("old-agent-off", running.clone());
    app.save_prefs();
    app.prefs.background = false;
    app.save_prefs();
    running.store(false, Ordering::Relaxed);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    app.step_old_agent(false);
    app.save_prefs();
    assert!(!on_disk(&app), "the user's off stays off");
    assert_eq!(app.background, Switch::Record { autostart: false, starts: 0 }, "and no agent is started");
}
