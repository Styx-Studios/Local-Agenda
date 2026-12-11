//! Form pieces the editors share: a labelled text row, a date and time row, the error line, the
//! calendar picker and the words for a reminder or a repeat.

use crate::app::LocalApp;
use crate::draft::{FormError, Repeat};
use crate::{i18n, tl};

/// Text field with its label above; `bad` draws it in the error color.
pub fn text_row(ui: &mut egui::Ui, label: &str, text: &mut String, multiline: bool) -> egui::Response {
    ui.add_space(4.0);
    let name = ui.label(label);
    let edit = if multiline { egui::TextEdit::multiline(text).desired_rows(3) } else { egui::TextEdit::singleline(text) };
    ui.add(edit.desired_width(f32::INFINITY)).labelled_by(name.id)
}

/// Whether Enter was just pressed in the single-line field of `response` (egui lets go of it then).
pub fn entered(ui: &egui::Ui, response: &egui::Response) -> bool {
    response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

/// A date field and, unless `date_only`, a time field on one row.
pub fn when_row(ui: &mut egui::Ui, label: &str, date: &mut String, time: &mut String, date_only: bool, bad: bool) {
    ui.add_space(4.0);
    let name = ui.label(label);
    ui.horizontal(|ui| {
        let color = if bad { ui.visuals().error_fg_color } else { ui.visuals().text_color() };
        ui.add(egui::TextEdit::singleline(date).hint_text(tl!("YYYY-MM-DD")).desired_width(96.0).text_color(color)).labelled_by(name.id);
        if !date_only {
            ui.add(egui::TextEdit::singleline(time).hint_text(tl!("HH:MM")).desired_width(56.0).text_color(color)).labelled_by(name.id);
        }
    });
}

pub fn error_text(error: FormError) -> &'static str {
    match error {
        FormError::EmptyTitle => tl!("Give it a title."),
        FormError::BadStart => tl!("The start is not a valid date and time (2026-12-31, 09:30)."),
        FormError::BadEnd => tl!("The end is not a valid date and time (2026-12-31, 09:30)."),
        FormError::EndBeforeStart => tl!("The end is before the start."),
        FormError::BadDue => tl!("The due date is not valid (2026-12-31)."),
    }
}

pub fn show_error(ui: &mut egui::Ui, error: Option<FormError>) {
    if let Some(error) = error {
        ui.add_space(4.0);
        ui.colored_label(ui.visuals().error_fg_color, error_text(error));
    }
}

/// Which calendar the item goes to (fixed once it exists).
pub fn calendar_row(app: &LocalApp, ui: &mut egui::Ui, cal: &mut usize, locked: bool) {
    ui.add_space(4.0);
    let name = ui.label(tl!("Calendar"));
    let current = app.name_of(*cal);
    ui.add_enabled_ui(!locked, |ui| {
        let combo = egui::ComboBox::from_id_salt("calendar-pick").selected_text(current).width(220.0).show_ui(ui, |ui| {
            // New items go only to calendars that take them.
            for index in (0..app.store.slots.len()).filter(|&i| !app.is_read_only(i)) {
                ui.selectable_value(cal, index, app.name_of(index));
            }
        });
        combo.response.labelled_by(name.id);
    });
}

/// The reminders an editor offers, in minutes before the start.
pub const REMINDER_PRESETS: [i32; 8] = [0, 5, 10, 15, 30, 60, 1440, 2880];

pub fn reminder_text(minutes: i32) -> String {
    match minutes {
        0 => tl!("At the time of the event").to_string(),
        5 => tl!("5 minutes before").to_string(),
        10 => tl!("10 minutes before").to_string(),
        15 => tl!("15 minutes before").to_string(),
        30 => tl!("30 minutes before").to_string(),
        60 => tl!("1 hour before").to_string(),
        1440 => tl!("1 day before").to_string(),
        2880 => tl!("2 days before").to_string(),
        other => i18n::tr_fmt("{minutes} minutes before", &[("minutes", &other.to_string())]),
    }
}

pub fn repeat_text(repeat: &Repeat) -> &'static str {
    match repeat {
        Repeat::Never => tl!("Does not repeat"),
        Repeat::Daily => tl!("Every day"),
        Repeat::Weekly => tl!("Every week"),
        Repeat::Monthly => tl!("Every month"),
        Repeat::Yearly => tl!("Every year"),
        Repeat::Custom(_) => tl!("Custom repeat (kept as it is)"),
    }
}
