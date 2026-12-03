//! The Reminders dialog (File > Reminders): the background agent, which calendars ring as an
//! alarm, the next reminders, and a test in one minute.

use super::{Outcome, frame};
use crate::app::LocalApp;
use crate::remind;
use crate::{clock, i18n, tl};

/// How many of the next reminders the dialog lists.
const NEXT_SHOWN: usize = 5;

pub fn show(app: &mut LocalApp, ctx: &egui::Context) -> Outcome {
    frame(
        ctx,
        tl!("Reminders"),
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
    super::background::switch(app, ui);
    if app.reminder_status.notifications == Some(false) {
        ui.colored_label(ui.visuals().warn_fg_color, tl!("Notifications from Local Agenda are turned off in the system settings."));
    }

    ui.add_space(8.0);
    ui.strong(tl!("Ring as an alarm"));
    ui.label(
        egui::RichText::new(tl!(
            "Calendars switched on ring with a looping sound and stay on screen until you stop or snooze them; the others show a plain reminder."
        ))
        .small()
        .weak(),
    );
    for index in 0..app.store.slots.len() {
        let path = app.store.slots[index].path.clone();
        let mut on = app.prefs.ring.contains(&path);
        if ui.checkbox(&mut on, app.name_of(index)).changed() {
            app.prefs.ring.retain(|p| p != &path);
            if on {
                app.prefs.ring.push(path);
            }
        }
    }

    ui.add_space(8.0);
    ui.strong(tl!("Next reminders"));
    if app.reminders.plan.is_empty() {
        ui.label(egui::RichText::new(tl!("No reminders in the next seven days.")).weak());
    }
    for alarm in app.reminders.plan.iter().take(NEXT_SHOWN) {
        let at = alarm.at.with_timezone(&app.zone.0).naive_local();
        let when = format!("{} {}", clock::short_date(at.date()), clock::time_text(at));
        let rings = if alarm.ring { format!(" · {}", tl!("rings")) } else { String::new() };
        ui.label(format!("{when}  {}{rings}", remind::text::title(alarm)));
    }
    if let Some(error) = &app.reminders.error {
        ui.colored_label(
            ui.visuals().error_fg_color,
            i18n::tr_fmt("The reminders could not be handed to the system: {error}", &[("error", error.as_str())]),
        );
    }

    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        if ui.button(tl!("Test reminder in 1 minute")).clicked() {
            test(app, false);
        }
        if ui.button(tl!("Test alarm in 1 minute")).clicked() {
            test(app, true);
        }
    });
}

fn test(app: &mut LocalApp, ring: bool) {
    if !app.reminders_live() {
        return;
    }
    match remind::test(ring, app.zone) {
        Ok(()) => app.toast(tl!("A test shows in one minute.").to_string(), None),
        Err(e) => app.toast(i18n::tr_fmt("The test could not be scheduled: {error}", &[("error", e.as_str())]), None),
    }
}
