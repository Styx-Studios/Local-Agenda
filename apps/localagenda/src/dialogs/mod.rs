//! Dialogs. Every one goes through [`frame`], which keeps the suite's two guards: the window fits
//! inside the app window (the body scrolls when it is taller than the screen), and the buttons sit
//! outside the scroll area so they are always visible.

mod background;
mod calendar;
mod confirm;
mod event;
mod fields;
mod open;
mod reminders;
mod settings;
mod subscribe;
mod task;

use std::path::PathBuf;

use crate::app::LocalApp;
use crate::draft::{EventForm, TaskForm};

pub use calendar::CalForm;
pub use open::{edit_entry, edit_task, finish_drag, new_event, new_event_at, new_task};
pub use subscribe::SubForm;

pub enum Dialog {
    None,
    Calendar(CalForm),
    /// File > Subscribe to a calendar by link...
    Subscribe(SubForm),
    Event(Box<EventForm>),
    Task(Box<TaskForm>),
    /// Remove a folder from the list (the files stay).
    Remove(PathBuf),
    /// Empty the trash of a calendar for good.
    EmptyTrash(PathBuf),
    /// File > Reminders.
    Reminders,
    /// The gear: language, theme and how the calendar is shown.
    Settings,
}

/// What a dialog's footer decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Open,
    Accept,
    Cancel,
    /// The item being edited goes to the trash.
    Delete,
}

/// Width of a dialog on a roomy window.
const WIDTH: f32 = 380.0;
/// Space kept around a dialog and taken by its title bar and footer.
const MARGIN: f32 = 24.0;
const CHROME: f32 = 110.0;

/// A centered dialog: `body` scrolls when it does not fit, `footer` (the buttons) never does.
pub fn frame(ctx: &egui::Context, title: &str, body: impl FnOnce(&mut egui::Ui), footer: impl FnOnce(&mut egui::Ui) -> Outcome) -> Outcome {
    let screen = ctx.content_rect();
    let width = WIDTH.min((screen.width() - 2.0 * MARGIN).max(200.0));
    let body_height = (screen.height() - CHROME - 2.0 * MARGIN).max(60.0);
    let mut outcome = Outcome::Open;
    let response = egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .min_width(width)
        .max_width(width)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().max_height(body_height).auto_shrink([false, true]).show(ui, body);
            ui.add_space(6.0);
            ui.separator();
            // One row: a right-to-left layout straight in the window would take its whole free height.
            outcome = ui.horizontal(|ui| footer(ui)).inner;
        });
    let _ = response;
    if outcome == Outcome::Open && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        outcome = Outcome::Cancel;
    }
    outcome
}

/// "Cancel" and the main button, right-aligned; the main one can be disabled.
pub fn buttons(ui: &mut egui::Ui, accept: &str, enabled: bool) -> Outcome {
    let mut outcome = Outcome::Open;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui.add_enabled(enabled, egui::Button::new(accept)).clicked() {
            outcome = Outcome::Accept;
        }
        if ui.button(crate::tl!("Cancel")).clicked() {
            outcome = Outcome::Cancel;
        }
    });
    outcome
}

/// Draws the open dialog (if any) and applies its outcome.
pub fn show(app: &mut LocalApp, ctx: &egui::Context) {
    let mut dialog = std::mem::replace(&mut app.dialog, Dialog::None);
    let outcome = match &mut dialog {
        Dialog::None => Outcome::Open,
        Dialog::Calendar(form) => calendar::show(app, ctx, form),
        Dialog::Subscribe(form) => subscribe::show(app, ctx, form),
        Dialog::Event(form) => event::show(app, ctx, form),
        Dialog::Task(form) => task::show(app, ctx, form),
        Dialog::Remove(path) => confirm::remove(app, ctx, path),
        Dialog::EmptyTrash(path) => confirm::empty_trash(app, ctx, path),
        Dialog::Reminders => reminders::show(app, ctx),
        Dialog::Settings => settings::show(app, ctx),
    };
    // A dialog that was replaced while it was drawn (a menu opened another) wins over the old one.
    if matches!(app.dialog, Dialog::None) && outcome == Outcome::Open {
        app.dialog = dialog;
    }
}

/// Like [`buttons`], with a "Delete" on the left when `can_delete` (an item that exists).
pub fn buttons_with_delete(ui: &mut egui::Ui, accept: &str, enabled: bool, can_delete: bool) -> Outcome {
    let mut outcome = Outcome::Open;
    ui.horizontal(|ui| {
        if can_delete && ui.button(crate::tl!("Delete")).clicked() {
            outcome = Outcome::Delete;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let main = buttons(ui, accept, enabled);
            if main != Outcome::Open {
                outcome = main;
            }
        });
    });
    outcome
}

/// The lock and the reason, at the top of an editor whose calendar is read-only.
pub fn locked_banner(app: &LocalApp, ui: &mut egui::Ui, cal: usize) {
    let Some(why) = crate::lock::reason(app, cal) else { return };
    ui.horizontal_wrapped(|ui| {
        crate::lock::icon(ui);
        ui.label(egui::RichText::new(why).color(ui.visuals().warn_fg_color));
    });
    ui.add_space(4.0);
}
