//! The toolbar (previous, next, today, the title, the view switcher) and the keyboard shortcuts.

use crate::app::{LocalApp, Page};
use crate::range::{self, View};
use crate::{clock, dialogs, tl};

pub fn view_name(view: View) -> &'static str {
    match view {
        View::Agenda => tl!("Agenda"),
        View::Day => tl!("Day"),
        View::Week => tl!("Week"),
        View::Month => tl!("Month"),
    }
}

/// The text over the views: the page name, or the days the calendar view covers.
fn title(app: &LocalApp) -> String {
    match app.page {
        Page::Tasks => tl!("Tasks").to_string(),
        Page::Trash => tl!("Trash").to_string(),
        Page::Conflicts => tl!("Conflicts").to_string(),
        Page::Calendar => match app.view {
            View::Month => clock::month_title(app.date),
            View::Agenda => tl!("Agenda").to_string(),
            View::Day => clock::long_date(app.date),
            View::Week => {
                let (from, to) = app.range();
                clock::range_title(from, to)
            }
        },
    }
}

/// Moves the calendar view one page back (`-1`) or forward (`1`).
pub fn step(app: &mut LocalApp, steps: i32) {
    app.date = range::shift(app.view, app.date, steps);
    app.scroll_grid = false;
}

pub fn toolbar(app: &mut LocalApp, ui: &mut egui::Ui) {
    egui::Panel::top("toolbar").show(ui, |ui| {
        ui.horizontal(|ui| {
            let calendar = app.page == Page::Calendar;
            ui.add_enabled_ui(calendar, |ui| {
                if ui.button("<").on_hover_text(tl!("Previous")).clicked() {
                    step(app, -1);
                }
                if ui.button(">").on_hover_text(tl!("Next")).clicked() {
                    step(app, 1);
                }
            });
            if ui.button(tl!("Today")).clicked() {
                app.go_today();
            }
            ui.heading(title(app));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if app.store.busy() {
                    ui.spinner();
                }
                if ui.selectable_label(app.page == Page::Tasks, tl!("Tasks")).clicked() {
                    app.page = Page::Tasks;
                }
                for view in View::ALL.iter().rev() {
                    let on = calendar && app.view == *view;
                    if ui.selectable_label(on, view_name(*view)).clicked() {
                        app.set_view(*view);
                    }
                }
            });
        });
    });
}

/// What a single-key shortcut does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Go {
    View(View),
    Tasks,
    Today,
    /// A new event (a new task on the task list).
    New,
}

/// The single-key shortcuts, the one source: [`shortcuts`] runs them, and the menus and the command
/// palette show them through [`key_text`].
pub const KEYS: [(egui::Key, Go); 7] = [
    (egui::Key::Num1, Go::View(View::Agenda)),
    (egui::Key::Num2, Go::View(View::Day)),
    (egui::Key::Num3, Go::View(View::Week)),
    (egui::Key::Num4, Go::View(View::Month)),
    (egui::Key::Num5, Go::Tasks),
    (egui::Key::T, Go::Today),
    (egui::Key::N, Go::New),
];

/// The key of `go` as the menus show it (`3`, `T`); empty when it has none.
pub fn key_text(go: Go) -> String {
    KEYS.iter().find(|(_, g)| *g == go).map(|(key, _)| key.symbol_or_name().to_string()).unwrap_or_default()
}

/// Undo, as [`shortcuts`] runs it and Edit > Undo shows it.
pub const UNDO: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Z);

/// Does what a single-key shortcut does.
pub fn run(app: &mut LocalApp, go: Go) {
    match go {
        Go::View(view) => app.set_view(view),
        Go::Tasks => app.page = Page::Tasks,
        Go::Today => app.go_today(),
        Go::New => {
            if app.page == Page::Tasks {
                dialogs::new_task(app)
            } else {
                dialogs::new_event(app)
            }
        }
    }
}

/// Keys: arrows move, the [`KEYS`] table (views, tasks, today, new), [`UNDO`] (Ctrl+Z, Cmd+Z) the bottom
/// bar's Undo. They do not fire while a text field has the keyboard or a dialog is open.
pub fn shortcuts(app: &mut LocalApp, ctx: &egui::Context) {
    if ctx.egui_wants_keyboard_input() || !matches!(app.dialog, dialogs::Dialog::None) || app.about_open || app.palette.is_open() {
        return;
    }
    if ctx.input_mut(|i| i.consume_shortcut(&UNDO)) {
        crate::status::undo(app);
    }
    let pressed = |key: egui::Key| ctx.input(|i| i.key_pressed(key) && !i.modifiers.any());
    if app.page == Page::Calendar {
        if pressed(egui::Key::ArrowLeft) {
            step(app, -1);
        }
        if pressed(egui::Key::ArrowRight) {
            step(app, 1);
        }
    }
    for (key, go) in KEYS {
        if pressed(key) {
            run(app, go);
        }
    }
}
