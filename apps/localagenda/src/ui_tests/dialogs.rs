//! Dialog guards (every dialog fits a narrow, short window and keeps its buttons in view) and the
//! editing flows driven through the widgets.

use std::path::Path;

use egui_kittest::kittest::{NodeT, Queryable};
use localagenda_core::{Event, Item, Reminder, Task, When, Zone};

use super::{app_with, fixture, harness, shot};
use crate::app::LocalApp;
use crate::dialogs::{CalForm, Dialog, SubForm};
use crate::draft::{EventForm, TaskForm};

const WIDTH: f32 = 340.0;
const HEIGHT: f32 = 420.0;
const CHROME: [&str; 10] = ["Save", "Cancel", "Create", "Remove", "Empty the trash", "Delete", "Title", "Edit event", "Close", "Subscribe"];

fn long_event() -> Event {
    let at = When::parse_input("2026-12-02T09:00", Zone::UTC).unwrap();
    let mut e = Event::new("long", &"A very long title that keeps going ".repeat(4), at);
    e.notes = Some("Line one\nLine two\nLine three\nLine four\nLine five\nLine six".into());
    e.location = Some("Somewhere ".repeat(12));
    e.reminders = [0, 5, 10, 60, 1440].map(|minutes_before| Reminder { minutes_before }).to_vec();
    e.origin = Some("Hameko".into());
    e
}

fn open_each(app: &mut LocalApp, which: usize, dir: &Path) {
    app.dialog = match which {
        0 => Dialog::Event(Box::new(EventForm::new(0, super::today().and_hms_opt(9, 0, 0).unwrap(), false))),
        1 => Dialog::Event(Box::new(EventForm::from_event(0, &long_event(), Zone::UTC))),
        2 => Dialog::Task(Box::new(TaskForm::from_task(0, &Task::new("t", "Buy milk"), Zone::UTC))),
        3 => Dialog::Calendar(CalForm::new_calendar()),
        4 => Dialog::Remove(dir.to_path_buf()),
        5 => Dialog::EmptyTrash(dir.to_path_buf()),
        6 => Dialog::Reminders,
        7 => Dialog::Settings,
        8 => {
            let mut form = SubForm::new();
            form.url = format!("webcal://calendars.example.org/{}", "very/long/path/".repeat(8));
            form.name = "Public holidays and school breaks".into();
            form.folder = Some(dir.join("a folder with a rather long name for a subscription"));
            form.bad_link = true;
            Dialog::Subscribe(form)
        }
        _ => Dialog::Calendar(CalForm::edit(dir.to_path_buf(), "Work".into(), egui::Color32::RED, Some(true))),
    };
}

#[test]
fn every_dialog_fits_a_narrow_window_with_its_buttons_in_view() {
    let dir = fixture("dialogs-fit");
    for which in 0..10 {
        let mut app = app_with("dialogs-fit", &[&dir]);
        open_each(&mut app, which, &dir);
        let mut harness = harness(app, WIDTH, HEIGHT);
        harness.run_steps(4);
        shot(&mut harness, &format!("dialog-{which}"));
        for node in harness.root().children_recursive() {
            let Some(rect) = node.accesskit_node().bounding_box() else { continue };
            // The text inside a field is clipped by the field itself, whatever its length.
            if rect.width() <= 0.0 || format!("{:?}", node.accesskit_node().role()) == "TextRun" {
                continue;
            }
            let label = node.accesskit_node().label().unwrap_or_default();
            assert!(rect.x0 >= 0.0 && rect.x1 <= f64::from(WIDTH), "dialog {which}: {label:?} outside the width: {rect:?}");
            if CHROME.contains(&label.as_str()) {
                assert!(rect.y0 >= 0.0 && rect.y1 <= f64::from(HEIGHT), "dialog {which}: {label:?} outside the height: {rect:?}");
            }
        }
    }
}

#[test]
fn saving_a_new_event_writes_a_file_in_the_calendar() {
    let dir = fixture("dialogs-save");
    let mut app = app_with("dialogs-save", &[&dir]);
    let mut form = EventForm::new(0, super::today().and_hms_opt(15, 0, 0).unwrap(), false);
    form.title = "Coffee".into();
    app.dialog = Dialog::Event(Box::new(form));
    let mut harness = harness(app, 900.0, 700.0);
    harness.run_steps(3);
    harness.get_by_label("Save").click();
    harness.run_steps(3);
    harness.state_mut().store.settle();
    assert!(matches!(harness.state().dialog, Dialog::None), "the dialog closes on save");
    let titles: Vec<String> = harness.state().store.items(0).iter().map(|i| i.title().to_string()).collect();
    assert!(titles.contains(&"Coffee".to_string()), "{titles:?}");
}

#[test]
fn a_wrong_form_stays_open_and_says_why() {
    let dir = fixture("dialogs-wrong");
    let mut app = app_with("dialogs-wrong", &[&dir]);
    app.dialog = Dialog::Event(Box::new(EventForm::new(0, super::today().and_hms_opt(15, 0, 0).unwrap(), false)));
    let mut harness = harness(app, 900.0, 700.0);
    harness.run_steps(3);
    harness.get_by_label("Save").click();
    harness.run_steps(3);
    assert!(matches!(harness.state().dialog, Dialog::Event(_)));
    harness.get_by_label("Give it a title.");
}

#[test]
fn deleting_moves_to_the_trash_and_undo_brings_it_back() {
    let dir = fixture("dialogs-delete");
    let mut app = app_with("dialogs-delete", &[&dir]);
    let event = app.store.items(0).iter().find_map(|i| if let Item::Event(e) = i { Some(e.clone()) } else { None }).unwrap();
    let before = app.store.items(0).len();
    app.dialog = Dialog::Event(Box::new(EventForm::from_event(0, &event, Zone::UTC)));
    let mut harness = harness(app, 900.0, 700.0);
    harness.run_steps(3);
    harness.get_by_label("Delete").click();
    harness.run_steps(3);
    harness.state_mut().store.settle();
    harness.run_steps(3);
    assert_eq!(harness.state().store.items(0).len(), before - 1);
    assert!(harness.state().toast.is_some(), "the bar offers Undo");
    harness.get_by_label("Undo").click();
    harness.run_steps(3);
    harness.state_mut().store.settle();
    assert_eq!(harness.state().store.items(0).len(), before);
}

#[test]
fn ctrl_z_undoes_a_delete_like_the_button() {
    let dir = fixture("dialogs-ctrl-z");
    let mut app = app_with("dialogs-ctrl-z", &[&dir]);
    let event = app.store.items(0).iter().find_map(|i| if let Item::Event(e) = i { Some(e.clone()) } else { None }).unwrap();
    let before = app.store.items(0).len();
    app.dialog = Dialog::Event(Box::new(EventForm::from_event(0, &event, Zone::UTC)));
    let mut harness = harness(app, 900.0, 700.0);
    harness.run_steps(3);
    harness.get_by_label("Delete").click();
    harness.run_steps(3);
    harness.state_mut().store.settle();
    harness.run_steps(3);
    assert_eq!(harness.state().store.items(0).len(), before - 1);
    for pressed in [true, false] {
        let key = egui::Event::Key { key: egui::Key::Z, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::COMMAND };
        harness.input_mut().events.push(key);
    }
    harness.run_steps(3);
    harness.state_mut().store.settle();
    assert_eq!(harness.state().store.items(0).len(), before, "Ctrl+Z brought it back");
    assert!(harness.state().toast.is_none(), "the offer is used up");
}

#[test]
fn ticking_has_a_due_date_starts_on_today() {
    let dir = fixture("dialogs-due");
    let mut app = app_with("dialogs-due", &[&dir]);
    let today = app.today;
    app.dialog = Dialog::Task(Box::new(crate::draft::TaskForm::new(0, None)));
    let mut harness = harness(app, 900.0, 700.0);
    harness.run_steps(3);
    harness.get_by_label("Has a due date").click();
    harness.run_steps(3);
    let Dialog::Task(form) = &harness.state().dialog else { panic!("the task dialog closed") };
    assert_eq!(form.due_date, today.format("%Y-%m-%d").to_string());
}

/// Types `text` into the dialog's Title field (focused when the dialog opens) and presses Enter.
fn type_title_and_enter(harness: &mut egui_kittest::Harness<'_, LocalApp>, text: &str) {
    harness.run_steps(3);
    if !text.is_empty() {
        harness.get_by_label("Title").type_text(text);
        harness.run_steps(1);
    }
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    harness.state_mut().store.settle();
}

#[test]
fn enter_in_the_task_title_saves_like_the_button() {
    let dir = fixture("dialogs-enter-task");
    let mut app = app_with("dialogs-enter-task", &[&dir]);
    app.dialog = Dialog::Task(Box::new(TaskForm::new(0, None)));
    let mut harness = harness(app, 900.0, 700.0);
    type_title_and_enter(&mut harness, "Water the plants");
    assert!(matches!(harness.state().dialog, Dialog::None), "Enter in the title saves and closes");
    let titles: Vec<String> = harness.state().store.items(0).iter().map(|i| i.title().to_string()).collect();
    assert!(titles.contains(&"Water the plants".to_string()), "{titles:?}");
}

#[test]
fn enter_in_the_event_title_saves_like_the_button() {
    let dir = fixture("dialogs-enter-event");
    let mut app = app_with("dialogs-enter-event", &[&dir]);
    app.dialog = Dialog::Event(Box::new(EventForm::new(0, super::today().and_hms_opt(15, 0, 0).unwrap(), false)));
    let mut harness = harness(app, 900.0, 700.0);
    type_title_and_enter(&mut harness, "Coffee");
    assert!(matches!(harness.state().dialog, Dialog::None), "Enter in the title saves and closes");
    let titles: Vec<String> = harness.state().store.items(0).iter().map(|i| i.title().to_string()).collect();
    assert!(titles.contains(&"Coffee".to_string()), "{titles:?}");
}

#[test]
fn enter_with_an_empty_title_does_not_save() {
    let dir = fixture("dialogs-enter-empty");
    let mut app = app_with("dialogs-enter-empty", &[&dir]);
    let before = app.store.items(0).len();
    app.dialog = Dialog::Task(Box::new(TaskForm::new(0, None)));
    let mut harness = harness(app, 900.0, 700.0);
    type_title_and_enter(&mut harness, "");
    assert!(matches!(harness.state().dialog, Dialog::Task(_)), "an empty title keeps the dialog open");
    harness.get_by_label("Give it a title.");
    assert_eq!(harness.state().store.items(0).len(), before);
    // The title field has the keyboard again, so the user types straight into it.
    assert!(harness.get_by_label("Title").is_focused(), "the title is focused again after the error");
}
