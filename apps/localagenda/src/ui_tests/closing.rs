//! Closing the app with something unsaved in it: by an update, by its X and at the end of the Windows session.

use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use craft_update::updater::Action;
use eframe::SessionEndPhase;
use egui_kittest::kittest::Queryable;
use local_ai::Connection;
use localagenda_core::Item;

use super::{app_with, fixture, harness, today};
use crate::ai::Ai;
use crate::ai::backend::Backend;
use crate::app::{LocalApp, Undo};
use crate::dialogs::{self, CalForm, Dialog, SubForm};
use crate::prefs::{Prefs, WindowSize};
use crate::testutil::tempdir;
use crate::worker::Cmd;

fn saved_prefs(app: &LocalApp) -> Prefs {
    Prefs::load_from(app.prefs_file.as_ref().unwrap())
}

fn session(app: &mut LocalApp, phase: SessionEndPhase) {
    eframe::App::on_session_end(app, &eframe::SessionEnding::new(phase));
}

/// Hands the calendar thread many changes of one event, and returns the title of the last one.
fn many_changes(app: &mut LocalApp, dir: &Path, count: usize) -> String {
    let dentist = |item: &Item| if let Item::Event(e) = item { Some(e.clone()).filter(|e| e.uid == "dentist") } else { None };
    let mut event = app.store.items(0).iter().find_map(dentist).unwrap();
    for n in 0..count {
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
    let last = many_changes(&mut app, &dir, 60);
    eframe::App::on_exit(&mut app, None);
    assert!(dentist_on_disk(&dir).contains(&format!("SUMMARY:{last}\r\n")), "the last change was still on its way");
}

/// A subscription made right before the close is in the list at the next opening.
#[test]
fn an_exit_lists_the_subscription_on_its_way() {
    let folder = tempdir("exit-subscribes-folder");
    let mut app = app_with("exit-subscribes", &[]);
    let url = "https://example.invalid/h.ics".into();
    app.send(Cmd::Subscribe { path: folder.clone(), name: "Holidays".into(), color: None, url, refresh_minutes: 60 });
    eframe::App::on_exit(&mut app, None);
    assert_eq!(saved_prefs(&app).calendars, [folder]);
}

/// The same at the end of the session.
#[test]
fn the_end_of_the_session_lists_the_subscription_on_its_way() {
    let folder = tempdir("session-subscribes-folder");
    let mut app = app_with("session-subscribes", &[]);
    let url = "https://example.invalid/h.ics".into();
    app.send(Cmd::Subscribe { path: folder.clone(), name: "Holidays".into(), color: None, url, refresh_minutes: 60 });
    session(&mut app, SessionEndPhase::Query);
    assert_eq!(saved_prefs(&app).calendars, [folder]);
}

/// Windows may end the process while a folder that does not answer is waited for: the preferences are written before.
#[test]
fn the_end_of_the_session_writes_the_preferences_before_it_waits() {
    let mut app = app_with("session-first", &[]);
    app.store.stuck();
    app.window.width = 1004;
    session(&mut app, SessionEndPhase::Query);
    let written = std::fs::metadata(app.prefs_file.as_ref().unwrap()).unwrap().modified().unwrap();
    assert_eq!(saved_prefs(&app).window.map(|w| w.width), Some(1004));
    let ago = SystemTime::now().duration_since(written).unwrap();
    assert!(ago >= Duration::from_millis(500), "written {ago:?} ago, after the wait");
}

/// Windows ends the process without closing the window: the size of the window and the changes on their way are
/// written when the system is answered, at both phases.
#[test]
fn the_end_of_the_session_writes_the_window_and_the_changes_on_their_way() {
    let dir = fixture("session-writes");
    let mut app = app_with("session-writes", &[&dir]);
    app.window = WindowSize { width: 1001, height: 702, maximized: false };
    let last = many_changes(&mut app, &dir, 10);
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

/// A folder where the preferences go: every save is refused, for the reason that is worth trying again.
fn refuse_prefs(app: &LocalApp) {
    let file = app.prefs_file.as_ref().unwrap();
    std::fs::remove_file(file).unwrap();
    std::fs::create_dir(file).unwrap();
}

/// As if the refusal had been a while ago.
fn age_the_refusal(app: &mut LocalApp) {
    let (_, at) = app.refused.as_mut().unwrap();
    *at = at.checked_sub(Duration::from_secs(10)).unwrap();
}

/// The frames that follow a refusal leave the disk alone for a while, and the bar says it once.
#[test]
fn refused_preferences_are_said_once_and_tried_again_after_a_while() {
    let mut app = app_with("prefs-refused-once", &[]);
    refuse_prefs(&app);
    app.prefs.week_starts_sunday = true;
    app.save_prefs();
    assert!(app.store.failure.take().is_some());
    let first = app.refused.as_ref().unwrap().1;
    app.save_prefs();
    assert_eq!(app.refused.as_ref().unwrap().1, first, "tried again at the next frame");
    age_the_refusal(&mut app);
    app.save_prefs();
    assert!(app.refused.as_ref().unwrap().1 >= first, "not tried again");
    assert_eq!(app.store.failure, None, "said again");
}

/// Back to what the file has, nothing is refused any more: the next refusal is news.
#[test]
fn a_refusal_after_the_preferences_were_put_back_is_said() {
    let mut app = app_with("prefs-refused-back", &[]);
    refuse_prefs(&app);
    app.prefs.week_starts_sunday = true;
    app.save_prefs();
    assert!(app.store.failure.take().is_some());
    app.prefs.week_starts_sunday = false;
    app.save_prefs();
    assert_eq!(app.store.failure, None);
    app.prefs.week_starts_sunday = true;
    app.save_prefs();
    assert!(app.store.failure.is_some(), "nobody was told");
}

/// The notice goes with its reason: once the preferences are saved, or put back to what the file has.
#[test]
fn the_notice_of_refused_preferences_goes_when_they_are_saved() {
    let mut app = app_with("prefs-notice-goes", &[]);
    refuse_prefs(&app);
    app.prefs.week_starts_sunday = true;
    app.save_prefs();
    assert!(app.store.failure.is_some());
    app.prefs.week_starts_sunday = false;
    app.save_prefs();
    assert_eq!(app.store.failure, None, "put back");

    app.prefs.week_starts_sunday = true;
    app.save_prefs();
    assert!(app.store.failure.is_some());
    std::fs::remove_dir(app.prefs_file.as_ref().unwrap()).unwrap();
    age_the_refusal(&mut app);
    app.save_prefs();
    assert!(saved_prefs(&app).week_starts_sunday);
    assert_eq!(app.store.failure, None, "saved");
}

/// A failure of a calendar that took the place of the notice stays: nobody has read it yet.
#[test]
fn a_failure_that_took_the_place_of_the_notice_stays() {
    let mut app = app_with("prefs-notice-replaced", &[]);
    refuse_prefs(&app);
    app.prefs.week_starts_sunday = true;
    app.save_prefs();
    let other = Some("the event was not saved".to_string());
    app.store.failure = other.clone();
    std::fs::remove_dir(app.prefs_file.as_ref().unwrap()).unwrap();
    age_the_refusal(&mut app);
    app.save_prefs();
    assert!(saved_prefs(&app).week_starts_sunday);
    assert_eq!(app.store.failure, other);
}

#[test]
fn refused_preferences_are_said_in_the_language_of_the_window() {
    let mut app = app_with("prefs-refused-pt", &[]);
    refuse_prefs(&app);
    app.prefs.week_starts_sunday = true;
    crate::i18n::set_language("pt-br");
    app.save_prefs();
    crate::i18n::set_language("en");
    let said = app.store.failure.unwrap();
    assert!(said.starts_with("as preferências não foram salvas ("), "{said}");
}

/// The shortest of a few runs, so a busy computer does not count. A save that insists sleeps 0.7 s in each.
#[cfg(windows)]
fn shortest(mut run: impl FnMut()) -> Duration {
    let runs = (0..4).map(|_| {
        let start = Instant::now();
        run();
        start.elapsed()
    });
    runs.min().unwrap()
}

/// The save of a frame, and of the end of the session, does not keep the window waiting for a disk that refuses.
#[cfg(windows)]
#[test]
fn a_save_refused_before_and_the_end_of_the_session_try_only_once() {
    const INSISTS: Duration = Duration::from_millis(600);
    let mut app = app_with("prefs-refused-fast", &[]);
    refuse_prefs(&app);
    app.prefs.week_starts_sunday = true;
    let phase = shortest(|| session(&mut app, SessionEndPhase::Query));
    assert!(phase < INSISTS, "the end of the session took {phase:?}");
    let again = shortest(|| {
        age_the_refusal(&mut app);
        app.save_prefs();
    });
    assert!(again < INSISTS, "the frame took {again:?}");
}

/// What was refused at the start of a phase is not tried again at its end: the time belongs to the calendars.
#[test]
fn a_phase_of_the_end_of_the_session_does_not_repeat_a_refused_save() {
    let mut app = app_with("session-refused", &[]);
    refuse_prefs(&app);
    app.store.stuck();
    app.window.width = 1005;
    session(&mut app, SessionEndPhase::Query);
    let tried = app.refused.as_ref().unwrap().1;
    assert!(tried.elapsed() >= Duration::from_millis(900), "tried again after the wait");
    session(&mut app, SessionEndPhase::Ending);
    assert!(app.refused.as_ref().unwrap().1 > tried, "the next phase does try");
}

/// Preferences that could not be written are not taken as saved: the app says so, and the exit tries them again.
#[test]
fn preferences_that_could_not_be_written_are_not_taken_as_saved() {
    let mut app = app_with("prefs-refused", &[]);
    let file = app.prefs_file.clone().unwrap();
    refuse_prefs(&app);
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

// ── An update waits for what is open ─────────────────────────────────────────────────────────────────────────

/// One turn of the update card, with `answer` in the place of the real card's. Returns what the card was told about
/// closing the app, and what the window was asked.
fn update_step(app: &mut LocalApp, input: egui::RawInput, answer: Action) -> (bool, Vec<egui::OutputCommand>, Vec<egui::ViewportCommand>) {
    let ctx = egui::Context::default();
    let mut answer = Some(answer);
    let mut told = None;
    let mut output = ctx.run_ui(input, |ui| {
        if let Some(answer) = answer.take() {
            app.update_step(ui.ctx(), |_, _, can_close| {
                told = Some(can_close);
                answer
            });
        }
    });
    // Nothing paints here.
    output.textures_delta.clear();
    // egui itself tells the window its theme in the first frame.
    let theirs = |command: &egui::ViewportCommand| matches!(command, egui::ViewportCommand::SetTheme(_));
    let asked = output.viewport_output.into_values().flat_map(|view| view.commands).filter(|c| !theirs(c)).collect();
    (told.unwrap(), output.platform_output.commands, asked)
}

fn can_close(app: &mut LocalApp) -> bool {
    update_step(app, egui::RawInput::default(), Action::None).0
}

#[test]
fn only_the_close_of_an_update_closes_the_window() {
    let mut app = app_with("update-close", &[]);
    let none = |app: &mut LocalApp| update_step(app, egui::RawInput::default(), Action::None);
    assert_eq!(none(&mut app), (true, vec![], vec![]));
    let (_, opened, asked) = update_step(&mut app, egui::RawInput::default(), Action::OpenUrl("https://example.invalid/".into()));
    assert!(matches!(&opened[..], [egui::OutputCommand::OpenUrl(open)] if open.url == "https://example.invalid/") && asked.is_empty());
    let (_, opened, asked) = update_step(&mut app, egui::RawInput::default(), Action::Close);
    assert!(opened.is_empty() && asked == [egui::ViewportCommand::Close]);
}

#[test]
fn an_update_waits_for_each_open_editor() {
    let (dir, locked) = (fixture("holds-editors"), fixture("holds-editors-locked"));
    localagenda_core::Calendar::open(&locked).unwrap().set_read_only(true).unwrap();
    let mut app = app_with("holds-editors", &[&dir, &locked]);
    assert!(can_close(&mut app));
    let entry = |app: &mut LocalApp, cal: usize| app.entries().iter().find(|e| e.cal == cal).cloned().unwrap();
    let task =
        |app: &LocalApp, cal: usize| app.store.items(cal).iter().find_map(|i| if let Item::Task(t) = i { Some(t.clone()) } else { None }).unwrap();

    dialogs::new_event(&mut app);
    assert!(!can_close(&mut app), "a new event");
    dialogs::new_task(&mut app);
    assert!(!can_close(&mut app), "a new task");
    let (mine, theirs) = (entry(&mut app, 0), entry(&mut app, 1));
    dialogs::edit_entry(&mut app, &mine);
    assert!(!can_close(&mut app), "an event being edited");
    dialogs::edit_entry(&mut app, &theirs);
    assert!(matches!(app.dialog, Dialog::Event(_)) && can_close(&mut app), "a read-only event only shows");
    let (mine, theirs) = (task(&app, 0), task(&app, 1));
    dialogs::edit_task(&mut app, 0, &mine);
    assert!(!can_close(&mut app), "a task being edited");
    dialogs::edit_task(&mut app, 1, &theirs);
    assert!(can_close(&mut app), "a read-only task only shows");

    for idle in [Dialog::None, Dialog::Remove(dir.clone()), Dialog::EmptyTrash(dir.clone()), Dialog::Reminders, Dialog::Settings] {
        app.dialog = idle;
        assert!(can_close(&mut app), "nothing typed is in it");
    }
}

#[test]
fn an_update_waits_for_what_was_typed_in_the_calendar_forms() {
    let folder = tempdir("holds-forms-folder");
    let mut app = app_with("holds-forms", &[]);
    app.dialog = Dialog::Calendar(CalForm::new_calendar());
    assert!(can_close(&mut app), "an empty new calendar");
    let mut chosen = CalForm::new_calendar();
    chosen.folder = Some(folder.clone());
    app.dialog = Dialog::Calendar(chosen);
    assert!(!can_close(&mut app), "a folder chosen");

    // Typed in the real form: its fields are its own.
    for (form, field) in [
        (CalForm::new_calendar(), "Name"),
        (CalForm::edit(folder.clone(), "Work".into(), egui::Color32::RED, Some(false)), "Name"),
        (CalForm::edit(folder.clone(), "Work".into(), egui::Color32::RED, Some(false)), "Read-only (no changes to its events and tasks)"),
    ] {
        app.dialog = Dialog::Calendar(form);
        assert!(can_close(&mut app), "just opened");
        let mut h = harness(app, 900.0, 700.0);
        h.run_steps(4);
        h.get_by_label(field).click();
        h.run_steps(2);
        if field == "Name" {
            h.input_mut().events.push(egui::Event::Text("x".into()));
        }
        h.run_steps(2);
        assert!(!can_close(h.state_mut()), "{field} changed");
        app = app_with("holds-forms", &[]);
    }

    app.dialog = Dialog::Subscribe(SubForm::new());
    assert!(can_close(&mut app), "an empty subscription");
    let changes: [fn(&mut SubForm, &Path); 5] = [
        |f, _| f.url = "webcal://".into(),
        |f, _| f.name = "Holidays".into(),
        |f, folder| f.folder = Some(folder.to_path_buf()),
        |f, _| f.color = egui::Color32::RED,
        |f, _| f.refresh_minutes = 60,
    ];
    for (n, change) in changes.into_iter().enumerate() {
        let mut form = SubForm::new();
        change(&mut form, &folder);
        app.dialog = Dialog::Subscribe(form);
        assert!(!can_close(&mut app), "change {n}");
    }
}

#[test]
fn an_update_waits_for_a_drag_only_while_the_button_is_down() {
    let mut app = app_with("holds-drag", &[]);
    app.drag = Some(crate::views::Drag { kind: crate::views::DragKind::Create, from: egui::pos2(5.0, 5.0) });
    let button = egui::Event::PointerButton {
        pos: egui::pos2(5.0, 5.0),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    };
    let down = egui::RawInput { events: vec![button], ..Default::default() };
    assert!(!update_step(&mut app, down, Action::None).0);
    assert!(can_close(&mut app), "a drag whose grid went away never ends by itself");
}

#[test]
fn an_update_waits_for_the_undo_of_the_ai_while_it_is_offered() {
    let mut app = app_with("holds-undo", &[]);
    app.toast("trash".into(), Some(Undo::Restore("x".into(), "y".into())));
    assert!(can_close(&mut app), "the trash keeps the item");
    app.toast("applied".into(), Some(Undo::Batch(Vec::new())));
    assert!(!can_close(&mut app));
    app.toast.as_mut().unwrap().until = std::time::Instant::now();
    app.ai.applied = Some(Vec::new());
    assert!(can_close(&mut app), "the undo in the chat has no end");
}

#[test]
fn an_update_waits_for_a_change_on_its_way() {
    let dir = fixture("holds-writes");
    let mut app = app_with("holds-writes", &[&dir]);
    app.send(Cmd::Load(dir.clone()));
    assert!(can_close(&mut app), "a read loses nothing");
    many_changes(&mut app, &dir, 60);
    assert!(!can_close(&mut app));
    app.store.settle();
    assert!(can_close(&mut app));
}

/// A folder dialog holds the update until its answer was taken.
#[test]
fn an_update_waits_for_the_folder_dialog() {
    let mut app = app_with("holds-picker", &[]);
    let answer = app.pickers.held_open();
    assert!(!can_close(&mut app), "the dialog is open");
    answer.send(tempdir("holds-picker-folder")).unwrap();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while app.pickers.busy() && std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(!app.pickers.busy() && !can_close(&mut app), "the answer still waits for its frame");
    assert_eq!(app.pickers.take().len(), 1);
    assert!(can_close(&mut app));
}

/// The old reminders leave the system before the new ones are in: an update in between would lose them until the app
/// opens again.
#[test]
fn an_update_waits_for_the_reminders_on_their_way_to_the_system() {
    let mut app = app_with("holds-delivery", &[]);
    let answer = app.reminders.held_open();
    assert!(!can_close(&mut app));
    answer.send(Ok(())).unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    while app.reminders.delivering() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(2));
        app.reminders.step(&app.store, &[], "en", app.zone);
    }
    assert!(can_close(&mut app));
}

/// There is no tray to go to: an X clicked with a form open closes the app. Nothing calls the close off, and the
/// window's size is saved.
#[test]
fn the_x_closes_for_real_and_remembers_the_window() {
    let mut app = app_with("x-closes", &[]);
    dialogs::new_event(&mut app);
    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    let mut input = egui::RawInput::default();
    input.viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
    app.window.width = 1003;
    let mut output = ctx.run_ui(input, |ui| {
        app.logic_step(ui.ctx());
        app.draw(ui);
    });
    output.textures_delta.clear();
    let asked: Vec<_> = output.viewport_output.into_values().flat_map(|view| view.commands).collect();
    assert!(!asked.contains(&egui::ViewportCommand::CancelClose), "{asked:?}");
    assert_eq!(saved_prefs(&app).window.map(|w| w.width), Some(1003));
}

/// An AI that answers only when the test lets it.
struct Held(std::sync::Mutex<std::sync::mpsc::Receiver<String>>);

impl Backend for Held {
    fn stream(&self, _: &Connection, _: &[local_ai::Msg], _: &mut dyn FnMut(&str)) -> Result<String, String> {
        self.0.lock().unwrap().recv().map_err(|e| e.to_string())
    }

    fn models(&self, _: &Connection, _: &str) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }

    fn connections(&self) -> Result<Vec<Connection>, String> {
        Ok(Vec::new())
    }

    fn save(&self, _: &Connection, _: &str) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn an_update_waits_for_the_answer_of_the_ai_and_for_its_proposal() {
    let dir = fixture("holds-ai");
    let mut app = app_with("holds-ai", &[&dir]);
    let (answer, answers) = std::sync::mpsc::channel();
    app.ai = Ai::new(std::sync::Arc::new(Held(std::sync::Mutex::new(answers))));
    let connection = Connection { id: "a".into(), provider: "custom".into(), label: "A".into(), base_url: String::new(), model: "m".into() };
    app.ai.use_connection(Some(connection));
    let ctx = egui::Context::default();
    app.ai_ask(&ctx, "Put a checkup on Friday");
    assert!(app.ai.busy() && !can_close(&mut app), "the answer is on its way");
    let call = r#"{"tool_calls":[{"name":"create_event","arguments":{"title":"Checkup","start":"2026-12-04T15:00","end":"2026-12-04T16:00"}}]}"#;
    answer.send(format!("Here.\n```json\n{call}\n```")).unwrap();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while app.ai.busy() && std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(2));
        app.ai_tick(&ctx);
    }
    assert!(app.ai.proposal.is_some() && !can_close(&mut app), "the proposal waits for Apply or Discard");
    // Closed, the panel shows neither the proposal nor its buttons: nobody would know what the update waits for.
    app.toggle_ai();
    assert!(!app.ai.open && can_close(&mut app), "held by what nobody sees");
    app.toggle_ai();
    assert!(app.ai.proposal.is_some() && !can_close(&mut app), "it is still there");
    app.ai.proposal = None;
    assert!(can_close(&mut app));
}

/// The connections form holds the update from the first letter until it is saved or left; what it saves goes to the
/// connection store of the test.
#[test]
fn an_update_waits_for_the_connections_form() {
    let backend = std::sync::Arc::new(crate::ai::backend::Canned::new(&[]));
    let mut app = app_with("holds-connection", &[]);
    app.ai = Ai::new(backend.clone());
    app.open_ai_settings();
    let mut h = harness(app, 1100.0, 700.0);
    h.run_steps(4);
    assert!(can_close(h.state_mut()), "just opened");
    // Not a key: any text does.
    h.get_by_role_and_label(egui::accesskit::Role::PasswordInput, "API key").click();
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::Text("x".into()));
    h.run_steps(2);
    assert!(!can_close(h.state_mut()), "a key typed");
    h.key_press(egui::Key::Backspace);
    h.run_steps(2);
    assert!(can_close(h.state_mut()), "and erased");
    for (field, text) in [("Base URL", "http://127.0.0.1:9/v1"), ("Model", "canned")] {
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, field).click();
        h.run_steps(2);
        h.input_mut().events.push(egui::Event::Text(text.into()));
        h.run_steps(2);
        assert!(!can_close(h.state_mut()), "{field} typed");
    }
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Save").click();
    h.run_steps(3);
    assert!(!h.state().ai.settings_open && can_close(h.state_mut()), "saved");
    let saved = backend.saved.lock().unwrap();
    assert_eq!(saved.iter().map(|c| c.model.as_str()).collect::<Vec<_>>(), ["canned"]);
}
