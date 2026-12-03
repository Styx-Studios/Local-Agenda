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

/// Keys: arrows move, `T` is today, `1` to `4` the views, `5` tasks, `N` a new event (a new task on
/// the task list), Ctrl+Z (Cmd+Z) the bottom bar's Undo. They do not fire while a text field has the
/// keyboard or a dialog is open.
pub fn shortcuts(app: &mut LocalApp, ctx: &egui::Context) {
    if ctx.egui_wants_keyboard_input() || !matches!(app.dialog, dialogs::Dialog::None) || app.about_open || app.palette.is_open() {
        return;
    }
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) {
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
    if pressed(egui::Key::T) {
        app.go_today();
    }
    for (key, view) in [(egui::Key::Num1, View::Agenda), (egui::Key::Num2, View::Day), (egui::Key::Num3, View::Week), (egui::Key::Num4, View::Month)]
    {
        if pressed(key) {
            app.set_view(view);
        }
    }
    if pressed(egui::Key::Num5) {
        app.page = Page::Tasks;
    }
    if pressed(egui::Key::N) {
        if app.page == Page::Tasks { dialogs::new_task(app) } else { dialogs::new_event(app) }
    }
}
