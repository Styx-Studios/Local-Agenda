//! The task editor: title, notes, an optional due date, done, and the calendar.

use localagenda_core::Item;

use super::fields::{calendar_row, show_error, text_row};
use super::{Outcome, frame};
use crate::app::LocalApp;
use crate::draft::{FormError, TaskForm};
use crate::worker::Cmd;
use crate::{i18n, tl};

pub fn show(app: &mut LocalApp, ctx: &egui::Context, form: &mut TaskForm) -> Outcome {
    let existing = form.original.is_some();
    let title = if existing { tl!("Edit task") } else { tl!("New task") };
    // An item of a read-only calendar opens to be read: the fields are disabled, Save and Delete too.
    let locked = existing && app.is_read_only(form.cal);
    let outcome = frame(
        ctx,
        title,
        |ui| {
            super::locked_banner(app, ui, form.cal);
            ui.add_enabled_ui(!locked, |ui| body(app, ui, form));
        },
        |ui| super::buttons_with_delete(ui, tl!("Save"), !locked, existing && !locked),
    );
    match outcome {
        Outcome::Accept | Outcome::Delete if locked => Outcome::Cancel,
        Outcome::Accept => match form.build(app.zone) {
            Ok(task) => {
                if let Some(slot) = app.store.slots.get(form.cal) {
                    let path = slot.path.clone();
                    app.send(Cmd::Save { path, item: Box::new(Item::Task(task)) });
                }
                Outcome::Accept
            }
            Err(e) => {
                form.error = Some(e);
                Outcome::Open
            }
        },
        Outcome::Delete => {
            if let (Some(original), Some(slot)) = (&form.original, app.store.slots.get(form.cal))
                && let Some(file) = original.file.clone()
            {
                let (path, title) = (slot.path.clone(), original.title.clone());
                app.send(Cmd::Trash { path, file, title });
            }
            Outcome::Accept
        }
        other => other,
    }
}

fn body(app: &LocalApp, ui: &mut egui::Ui, form: &mut TaskForm) {
    if let Some(who) = form.original.as_ref().and_then(|t| t.origin.as_deref()) {
        ui.colored_label(ui.visuals().hyperlink_color, i18n::tr_fmt("Created by {origin}", &[("origin", who)]));
    }
    let title = text_row(ui, tl!("Title"), &mut form.title, false);
    if form.fresh {
        title.request_focus();
        form.fresh = false;
    }
    text_row(ui, tl!("Notes"), &mut form.notes, true);
    ui.add_space(4.0);
    // Ticking the box starts the date on today, the likeliest answer, instead of an empty field.
    if ui.checkbox(&mut form.has_due, tl!("Has a due date")).changed() && form.has_due && form.due_date.trim().is_empty() {
        form.due_date = app.today.format("%Y-%m-%d").to_string();
    }
    if form.has_due {
        let bad = form.error == Some(FormError::BadDue);
        super::fields::when_row(ui, tl!("Due"), &mut form.due_date, &mut String::new(), true, bad);
    }
    ui.add_space(4.0);
    ui.checkbox(&mut form.done, tl!("Done"));
    calendar_row(app, ui, &mut form.cal, form.original.is_some());
    show_error(ui, form.error);
}
