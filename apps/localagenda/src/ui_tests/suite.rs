//! The suite's controls: search, AI, theme and gear at the right of the menu bar, the command palette,
//! and the Settings dialog.

use craft_icons::ThemeMode;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use super::{app_with, fixture, harness, shot};
use crate::app::{LocalApp, Page};
use crate::dialogs::Dialog;
use crate::prefs::{Prefs, WindowSize};

pub const SEARCH: usize = 0;
pub const AI: usize = 1;
const THEME: usize = 2;
const GEAR: usize = 3;

/// The four icon buttons at the right of the menu bar, left to right.
fn bar_buttons(harness: &Harness<'_, LocalApp>) -> Vec<egui::Rect> {
    let middle = harness.ctx.content_rect().center().x;
    let mut rects: Vec<egui::Rect> = harness
        .get_all_by_role(Role::Button)
        .map(|node| node.rect())
        .filter(|rect| rect.min.y < 24.0 && rect.width() < 40.0 && rect.min.x > middle)
        .collect();
    rects.sort_by(|a, b| a.min.x.total_cmp(&b.min.x));
    rects
}

fn click_at(harness: &mut Harness<'_, LocalApp>, pos: egui::Pos2) {
    let button = egui::PointerButton::Primary;
    harness.input_mut().events.push(egui::Event::PointerMoved(pos));
    harness.run_steps(1);
    harness.input_mut().events.push(egui::Event::PointerButton { pos, button, pressed: true, modifiers: egui::Modifiers::NONE });
    harness.run_steps(1);
    harness.input_mut().events.push(egui::Event::PointerButton { pos, button, pressed: false, modifiers: egui::Modifiers::NONE });
    harness.run_steps(2);
}

pub fn click_bar(harness: &mut Harness<'_, LocalApp>, index: usize) {
    let rects = bar_buttons(harness);
    assert_eq!(rects.len(), 4, "the menu bar ends with search, AI, theme and gear: {rects:?}");
    click_at(harness, rects[index].center());
}

pub fn press(harness: &mut Harness<'_, LocalApp>, key: egui::Key, modifiers: egui::Modifiers) {
    for pressed in [true, false] {
        harness.input_mut().events.push(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
    }
    harness.run_steps(2);
}

pub fn ready(name: &str) -> Harness<'static, LocalApp> {
    let cal = fixture(name);
    let mut h = harness(app_with(name, &[&cal]), 1100.0, 700.0);
    // The language list names each language in its own script (日本語): the app's fonts, as at start.
    crate::fonts::install(&h.ctx);
    h.run_steps(3);
    h
}

#[test]
fn the_theme_button_cycles_the_three_modes_and_saves_the_choice() {
    let mut h = ready("suite-theme");
    assert_eq!(h.state().prefs.mode(), ThemeMode::System);
    for want in [ThemeMode::Light, ThemeMode::Dark, ThemeMode::System] {
        click_bar(&mut h, THEME);
        assert_eq!(h.state().prefs.mode(), want);
    }
    click_bar(&mut h, THEME);
    assert_eq!(h.ctx.options(|o| o.theme_preference), egui::ThemePreference::Light);
    shot(&mut h, "suite-light");
    h.state_mut().save_prefs();
    let file = h.state().prefs_file.clone().expect("a test prefs file");
    assert_eq!(Prefs::load_from(&file).mode(), ThemeMode::Light);
}

#[test]
fn the_search_icon_and_ctrl_k_open_the_palette_and_run_a_command() {
    let mut h = ready("suite-palette");
    click_bar(&mut h, SEARCH);
    assert!(h.state().palette.is_open());
    shot(&mut h, "suite-palette");
    press(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!h.state().palette.is_open());

    press(&mut h, egui::Key::K, egui::Modifiers::COMMAND);
    assert!(h.state().palette.is_open());
    h.input_mut().events.push(egui::Event::Text("tasks".into()));
    h.run_steps(2);
    press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(!h.state().palette.is_open());
    assert_eq!(h.state().page, Page::Tasks);
}

#[test]
fn every_palette_command_runs_without_leaving_a_stray_state() {
    let cal = fixture("suite-commands");
    let app = app_with("suite-commands", &[&cal]);
    let ids: Vec<String> = app.commands(&egui::Context::default()).into_iter().map(|c| c.id).collect();
    for needed in ["file.new_event", "edit.undo", "view.week", "view.tasks", "settings.open", "settings.theme.dark", "help.about"] {
        assert!(ids.iter().any(|id| id == needed), "the palette lacks {needed}: {ids:?}");
    }
    let mut h = harness(app, 1100.0, 700.0);
    for id in ids.iter().filter(|id| !matches!(id.as_str(), "file.quit" | "file.add_folder" | "help.updates")) {
        h.state_mut().run_command(&egui::Context::default(), id);
        h.state_mut().dialog = Dialog::None;
        h.state_mut().about_open = false;
        h.run_steps(1);
    }
}

#[test]
fn the_gear_opens_settings_where_language_and_theme_change() {
    let mut h = ready("suite-gear");
    click_bar(&mut h, GEAR);
    assert!(matches!(h.state().dialog, Dialog::Settings));
    // A window's first frames only measure it; clicks land after that.
    h.run_steps(3);
    shot(&mut h, "suite-settings");
    h.get_by_role_and_label(Role::CheckBox, "Week starts on Sunday").click();
    h.run_steps(2);
    assert!(h.state().prefs.week_starts_sunday);
    h.get_by_label("Dark").click();
    h.run_steps(2);
    assert_eq!(h.state().prefs.mode(), ThemeMode::Dark);
    h.get_by_role(Role::ComboBox).click();
    h.run_steps(2);
    h.get_by_label("Português (Brasil)").click();
    h.run_steps(2);
    assert_eq!(h.state().prefs.language, "pt-br");
    // The window is named by its title: in Portuguese it is measured again before it takes clicks.
    h.run_steps(3);
    assert!(h.get_all_by_label("Configurações").count() > 0);
    h.get_by_label("Fechar").click();
    h.run_steps(2);
    assert!(matches!(h.state().dialog, Dialog::None));
}

const BACKGROUND: &str = "Run in the background and start with the system";

fn background_box(h: &Harness<'_, LocalApp>) -> Option<egui::accesskit::Toggled> {
    h.get_by_role_and_label(Role::CheckBox, BACKGROUND).accesskit_node().toggled()
}

#[test]
fn the_background_switch_in_settings_is_the_one_in_reminders() {
    use crate::remind::autostart::Switch;
    use egui::accesskit::Toggled;
    let mut h = ready("suite-background");
    click_bar(&mut h, GEAR);
    h.run_steps(3);
    assert_eq!(background_box(&h), Some(Toggled::False));
    h.get_by_role_and_label(Role::CheckBox, BACKGROUND).click();
    h.run_steps(2);
    assert!(h.state().prefs.background, "the preference is on");
    assert_eq!(h.state().background, Switch::Record { autostart: true, starts: 1 }, "starting with the system is on, and the agent was started");
    let file = h.state().prefs_file.clone().unwrap();
    assert!(Prefs::load_from(&file).background, "saved at once: the agent reads it from the file");
    h.get_by_label("Close").click();
    h.run_steps(2);

    h.get_by_label("File").click();
    h.run();
    h.get_by_label("Reminders...").click();
    h.run_steps(3);
    assert_eq!(background_box(&h), Some(Toggled::True), "Reminders shows the same switch, on");
    h.get_by_role_and_label(Role::CheckBox, BACKGROUND).click();
    h.run_steps(2);
    assert!(!h.state().prefs.background);
    assert_eq!(h.state().background, Switch::Record { autostart: false, starts: 1 });
    h.get_by_label("Close").click();
    h.run_steps(2);
    click_bar(&mut h, GEAR);
    h.run_steps(3);
    assert_eq!(background_box(&h), Some(Toggled::False), "and Settings follows Reminders back");
}

#[test]
fn settings_fits_the_smallest_window() {
    let cal = fixture("suite-small");
    let [w, hgt] = WindowSize::MIN;
    let mut h = harness(app_with("suite-small", &[&cal]), w, hgt);
    h.state_mut().dialog = Dialog::Settings;
    h.run_steps(3);
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, hgt));
    for label in ["Language", "Theme", "Week starts on Sunday", BACKGROUND, "Close"] {
        let rect = h.get_by_label(label).rect();
        assert!(window.contains_rect(rect), "{label} at {rect:?} leaves the {w}x{hgt} window");
    }
    shot(&mut h, "suite-settings-small");
    // The four bar buttons still fit next to the menus at the smallest width.
    assert_eq!(bar_buttons(&h).len(), 4);
}

/// Every screen and dialog, as a way to put the app in that state.
#[allow(clippy::type_complexity)]
fn reach_setups(dir: &std::path::Path) -> Vec<(String, Box<dyn Fn(&mut LocalApp)>)> {
    use crate::app::Page;
    use crate::dialogs::{CalForm, SubForm};
    use crate::draft::{EventForm, TaskForm};
    use crate::range::View;
    use localagenda_core::{Event, Task, When, Zone};

    let mut list: Vec<(String, Box<dyn Fn(&mut LocalApp)>)> = Vec::new();
    for view in View::ALL {
        list.push((format!("view {}", view.id()), Box::new(move |app| app.set_view(view))));
    }
    list.push(("tasks".into(), Box::new(|app| app.page = Page::Tasks)));
    list.push(("trash".into(), Box::new(|app| app.page = Page::Trash)));
    list.push(("conflicts".into(), Box::new(|app| app.page = Page::Conflicts)));
    list.push(("command palette".into(), Box::new(|app| app.palette.open())));
    list.push(("about".into(), Box::new(|app| app.about_open = true)));
    list.push((
        "AI chat".into(),
        Box::new(|app| {
            app.ai = crate::ai::Ai::new(std::sync::Arc::new(crate::ai::backend::Canned::new(&[])));
            app.ai.open = true;
        }),
    ));
    list.push((
        "AI chat with a connection".into(),
        Box::new(|app| {
            app.ai = crate::ai::Ai::new(std::sync::Arc::new(crate::ai::backend::Canned::new(&[])));
            app.ai.use_connection(Some(local_ai::Connection {
                id: "localagenda".into(),
                provider: "custom".into(),
                label: "Test AI".into(),
                base_url: "http://127.0.0.1:9/v1".into(),
                model: "canned".into(),
            }));
            app.ai.open = true;
        }),
    ));
    let day = super::today().and_hms_opt(9, 0, 0).unwrap_or_default();
    list.push(("new event".into(), Box::new(move |app| app.dialog = Dialog::Event(Box::new(EventForm::new(0, day, false))))));
    list.push(("new all-day event".into(), Box::new(move |app| app.dialog = Dialog::Event(Box::new(EventForm::new(0, day, true))))));
    list.push((
        "edit event".into(),
        Box::new(|app| {
            let at = When::parse_input("2026-12-02T09:00", Zone::UTC).unwrap();
            let mut event = Event::new("e", "Standup", at);
            event.notes = Some("Notes".into());
            event.location = Some("Room 2".into());
            event.reminders = vec![localagenda_core::Reminder { minutes_before: 10 }];
            app.dialog = Dialog::Event(Box::new(EventForm::from_event(0, &event, Zone::UTC)));
        }),
    ));
    list.push(("new task".into(), Box::new(|app| app.dialog = Dialog::Task(Box::new(TaskForm::new(0, None))))));
    list.push((
        "edit task".into(),
        Box::new(|app| app.dialog = Dialog::Task(Box::new(TaskForm::from_task(0, &Task::new("t", "Buy milk"), Zone::UTC)))),
    ));
    list.push(("new calendar".into(), Box::new(|app| app.dialog = Dialog::Calendar(CalForm::new_calendar()))));
    let folder = dir.to_path_buf();
    list.push((
        "edit calendar".into(),
        Box::new({
            let folder = folder.clone();
            move |app| app.dialog = Dialog::Calendar(CalForm::edit(folder.clone(), "Work".into(), egui::Color32::RED, Some(true)))
        }),
    ));
    list.push(("subscribe".into(), Box::new(|app| app.dialog = Dialog::Subscribe(SubForm::new()))));
    list.push((
        "remove a calendar".into(),
        Box::new({
            let folder = folder.clone();
            move |app| app.dialog = Dialog::Remove(folder.clone())
        }),
    ));
    list.push(("empty the trash".into(), Box::new(move |app| app.dialog = Dialog::EmptyTrash(folder.clone()))));
    list.push(("reminders".into(), Box::new(|app| app.dialog = Dialog::Reminders)));
    list.push(("settings".into(), Box::new(|app| app.dialog = Dialog::Settings)));
    list
}

#[test]
fn tab_reaches_every_control() {
    let dir = fixture("reach");
    let mut problems = Vec::new();
    let setups = reach_setups(&dir);
    // The palette is a composite: Tab takes focus to its list and the arrow keys move inside it.
    let options = |name: &str| {
        if name == "command palette" { craft_a11y::Options::default().without_composite_items() } else { craft_a11y::Options::default() }
    };
    for (name, setup) in &setups {
        for (variant, calendars) in [("with a calendar", vec![dir.as_path()]), ("empty", Vec::new())] {
            // Dialogs and the welcome page are checked on the populated app only once.
            if variant == "empty" && !matches!(name.as_str(), "view agenda" | "tasks" | "new event") {
                continue;
            }
            let mut app = app_with("reach", &calendars);
            setup(&mut app);
            let mut h = harness(app, 1100.0, 700.0);
            crate::fonts::install(&h.ctx);
            h.run_steps(4);
            for finding in craft_a11y::not_reached_by_tab(&mut h, &options(name)) {
                problems.push(format!("{name} ({variant}): {finding}"));
            }
        }
    }
    assert!(problems.is_empty(), "Tab does not reach: {problems:#?}");
}
