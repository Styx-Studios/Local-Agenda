//! Settings (the gear in the top bar, File > Settings): the interface language, the theme, how
//! the calendar is shown, and the background reminders (the same switch as File > Reminders). Every change applies at once and is saved with the preferences.

use craft_icons::ThemeMode;

use super::{Outcome, frame};
use crate::app::LocalApp;
use crate::{i18n, suite, tl};

pub fn show(app: &mut LocalApp, ctx: &egui::Context) -> Outcome {
    frame(
        ctx,
        tl!("Settings"),
        |ui| body(app, ui),
        |ui| {
            let mut outcome = Outcome::Open;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(tl!("Close")).clicked() {
                    outcome = Outcome::Cancel;
                }
            });
            outcome
        },
    )
}

fn body(app: &mut LocalApp, ui: &mut egui::Ui) {
    egui::Grid::new("settings-grid").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        let label = ui.label(tl!("Language"));
        let current = app.prefs.language.clone();
        let mut chosen = current.clone();
        let shown = if current == i18n::AUTO { tl!("Automatic").to_string() } else { i18n::name_of(&current).to_string() };
        egui::ComboBox::from_id_salt("settings-language")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut chosen, i18n::AUTO.to_string(), tl!("Automatic"));
                for (code, name) in i18n::languages() {
                    ui.selectable_value(&mut chosen, code.to_string(), name);
                }
            })
            .response
            .labelled_by(label.id);
        if chosen != current {
            app.prefs.language = chosen;
            i18n::set_language(&app.prefs.language);
        }
        ui.end_row();

        ui.label(tl!("Theme"));
        ui.horizontal(|ui| {
            let mut mode = app.prefs.mode();
            for choice in ThemeMode::EVERY {
                ui.selectable_value(&mut mode, choice, suite::mode_name(choice));
            }
            if mode != app.prefs.mode() {
                app.set_mode(ui.ctx(), mode);
            }
        });
        ui.end_row();
    });
    ui.add_space(8.0);
    ui.checkbox(&mut app.prefs.week_starts_sunday, tl!("Week starts on Sunday"));
    ui.checkbox(&mut app.prefs.sidebar, tl!("Show the calendar list"));
    ui.add_space(8.0);
    super::background::switch(app, ui);
}
