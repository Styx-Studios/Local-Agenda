//! Closing the app with something unsaved in it: by an update, by its X and at the end of the Windows session.

use std::path::Path;

use egui_kittest::kittest::Queryable;
use eframe::SessionEndPhase;
use localagenda_core::Item;

use super::{app_with, fixture, harness, today};
use crate::app::LocalApp;
use crate::dialogs::{self, Dialog};
use crate::prefs::{Prefs, WindowSize};
use crate::worker::Cmd;

fn saved_prefs(app: &LocalApp) -> Prefs {
    Prefs::load_from(app.prefs_file.as_ref().unwrap())
}

fn session(app: &mut LocalApp, phase: SessionEndPhase) {
    eframe::App::on_session_end(app, &eframe::SessionEnding::new(phase));
}

/// Hands the calendar thread many changes of one event, and returns the title of the last one.
fn many_changes(app: &mut LocalApp, dir: &Path) -> String {
    let item = app.store.items(0).iter().find(|i| matches!(i, Item::Event(e) if e.uid == "dentist")).cloned().unwrap();
    let Item::Event(mut event) = item else { unreachable!() };
    for n in 0..60 {
        event.title = format!("Dentist {n}");
        app.send(Cmd::Save { path: dir.to_path_buf(), item: Box::new(Item::Event(event.clone())) });
    }
    event.title
}

fn dentist_on_disk(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("dentist.ics")).unwrap()
}

/// The window closes and the process ends: what the calendar thread still had to write is written first.
#[test]
fn an_exit_waits_for_the_changes_on_their_way() {
    let dir = fixture("exit-writes");
    let mut app = app_with("exit-writes", &[&dir]);
    let last = many_changes(&mut app, &dir);
    eframe::App::on_exit(&mut app, None);
    assert!(dentist_on_disk(&dir).contains(&format!("SUMMARY:{last}\r\n")), "the last change was still on its way");
}

/// Windows ends the process without closing the window: the size of the window and the changes on their way are
/// written when the system is answered, at both phases.
#[test]
fn the_end_of_the_session_writes_the_window_and_the_changes_on_their_way() {
    let dir = fixture("session-writes");
    let mut app = app_with("session-writes", &[&dir]);
    app.window = WindowSize { width: 1001, height: 702, maximized: false };
    let last = many_changes(&mut app, &dir);
    session(&mut app, SessionEndPhase::Query);
    assert_eq!(saved_prefs(&app).window, Some(app.window));
    assert!(dentist_on_disk(&dir).contains(&format!("SUMMARY:{last}\r\n")), "the last change was still on its way");
    app.window.maximized = true;
    session(&mut app, SessionEndPhase::Ending);
    assert!(saved_prefs(&app).window.is_some_and(|w| w.maximized), "what changed since `Query`");
}

/// While the window stops an agent from 0.9, the file says that the background is off. A session that ends then must
/// not leave it off for good; one that goes on after all goes back to stopping that agent.
#[test]
fn the_end_of_the_session_writes_the_background_as_the_user_has_it() {
    let mut app = app_with("session-old-agent", &[]);
    app.prefs.background = true;
    app.old_agent = Some(crate::remind::restart::OldAgent::new(std::time::Instant::now(), Box::new(|| true)));
    app.save_prefs();
    assert!(!saved_prefs(&app).background);
    session(&mut app, SessionEndPhase::Query);
    assert!(saved_prefs(&app).background, "lost with the session");
    session(&mut app, SessionEndPhase::Cancelled);
    assert!(app.old_agent.is_some());
    app.save_prefs();
    assert!(!saved_prefs(&app).background, "the session goes on, and the old agent quits only when the file says off");
}

/// Preferences that could not be written are not taken as saved: the app says so, and the exit tries them again.
#[test]
fn preferences_that_could_not_be_written_are_not_taken_as_saved() {
    let mut app = app_with("prefs-refused", &[]);
    let file = app.prefs_file.clone().unwrap();
    // A folder where the file goes.
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    app.prefs.week_starts_sunday = true;
    app.save_prefs();
    assert!(app.store.failure.is_some(), "nobody was told");
    std::fs::remove_dir(&file).unwrap();
    eframe::App::on_exit(&mut app, None);
    assert!(saved_prefs(&app).week_starts_sunday, "forgotten after the first refusal");
}

pub fn a_release() -> craft_update::Release {
    // No file of it is for any system: not even an app that forgets to refuse gets to the network or to a file.
    let nothing = craft_update::Asset { name: "nothing.txt".into(), size: 0, url: String::new(), sha256: None };
    craft_update::Release {
        tag: "v99.0.0".into(),
        version: None,
        name: "Local Agenda v99.0.0".into(),
        published_at: None,
        html_url: "https://example.invalid/v99.0.0".into(),
        notes: String::new(),
        prerelease: false,
        assets: vec![nothing],
    }
}

/// The real card, as each frame shows it: with a form open, UPDATE AND RESTART is refused and nothing is installed.
///
/// A program run by cargo is offered only the download, unless a variable says otherwise, and a debug build alone
/// reads it: the test runs itself again with that variable.
#[cfg(debug_assertions)]
#[test]
fn the_update_card_of_the_frame_refuses_over_an_open_form() {
    const NAME: &str = "ui_tests::closing::the_update_card_of_the_frame_refuses_over_an_open_form";
    if std::env::var_os(craft_update::self_update::DEV_VAR).is_none() {
        let mut again = std::process::Command::new(std::env::current_exe().unwrap());
        again.args(["--exact", NAME, "--nocapture"]).env(craft_update::self_update::DEV_VAR, "1").env_remove("CRAFT_UPDATE_TEST_DIR");
        let again = again.output().unwrap();
        let said = String::from_utf8_lossy(&again.stdout);
        assert!(again.status.success() && said.contains("1 passed"), "{said}\n{}", String::from_utf8_lossy(&again.stderr));
        return;
    }
    let dir = fixture("update-refused");
    let mut app = app_with("update-refused", &[&dir]);
    dialogs::new_event_at(&mut app, today().and_hms_opt(9, 0, 0).unwrap(), false);
    let mut h = harness(app, 900.0, 900.0);
    h.run_steps(2);
    h.state_mut().updater.offer(a_release());
    h.run_steps(3);
    h.get_by_label("UPDATE AND RESTART").click();
    h.run_steps(3);
    h.get_by_label_contains("Save or close your open work first");
    assert!(matches!(h.state().dialog, Dialog::Event(_)));
}
