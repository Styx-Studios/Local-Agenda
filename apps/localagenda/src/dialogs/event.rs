//! The event editor: title, all-day, start, end, location, notes, reminders, a simple repeat and
//! the calendar. Saving writes through the calendar thread; Delete moves the file to the trash
//! (the bar at the bottom then offers Undo).

use localagenda_core::Item;

use super::fields::{REMINDER_PRESETS, calendar_row, reminder_text, repeat_text, show_error, text_row, when_row};
use super::{Outcome, frame};
use crate::app::LocalApp;
use crate::draft::{EventForm, FormError, Repeat};
use crate::worker::Cmd;
use crate::{i18n, tl};

pub fn show(app: &mut LocalApp, ctx: &egui::Context, form: &mut EventForm) -> Outcome {
    let existing = form.original.is_some();
    let title = if existing { tl!("Edit event") } else { tl!("New event") };
    // An item of a read-only calendar opens to be read: the fields are disabled, Save and Delete too.
    let locked = existing && app.is_read_only(form.cal);
    let mut submit = false;
    let outcome = frame(
        ctx,
        title,
        |ui| {
            super::locked_banner(app, ui, form.cal);
            submit = ui.add_enabled_ui(!locked, |ui| body(app, ui, form)).inner;
        },
        |ui| super::buttons_with_delete(ui, tl!("Save"), !locked, existing && !locked),
    );
    // Enter in the title is the Save button, with the same checks.
    let outcome = if submit && outcome == Outcome::Open { Outcome::Accept } else { outcome };
    match outcome {
        Outcome::Accept | Outcome::Delete if locked => Outcome::Cancel,
        Outcome::Accept => match form.build(app.zone) {
            Ok(ev) => {
                if let Some(slot) = app.store.slots.get(form.cal) {
                    let path = slot.path.clone();
                    app.send(Cmd::Save { path, item: Box::new(Item::Event(ev)) });
                }
                Outcome::Accept
            }
            Err(e) => {
                // An empty title gives the keyboard back to the title field.
                form.fresh |= e == FormError::EmptyTitle;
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

/// Returns whether Enter was pressed in the title.
fn body(app: &LocalApp, ui: &mut egui::Ui, form: &mut EventForm) -> bool {
    if let Some(who) = form.original.as_ref().and_then(|e| e.origin.as_deref()) {
        ui.colored_label(ui.visuals().hyperlink_color, i18n::tr_fmt("Created by {origin}", &[("origin", who)]));
    }
    let title = text_row(ui, tl!("Title"), &mut form.title, false);
    if form.fresh {
        title.request_focus();
        form.fresh = false;
    }
    let submit = super::fields::entered(ui, &title);
    ui.add_space(4.0);
    ui.checkbox(&mut form.all_day, tl!("All day"));
    let bad = |e| form.error == Some(e);
    let (bad_start, bad_end) = (bad(FormError::BadStart) || bad(FormError::EndBeforeStart), bad(FormError::BadEnd) || bad(FormError::EndBeforeStart));
    when_row(ui, tl!("Starts"), &mut form.start_date, &mut form.start_time, form.all_day, bad_start);
    when_row(ui, tl!("Ends"), &mut form.end_date, &mut form.end_time, form.all_day, bad_end);
    text_row(ui, tl!("Location"), &mut form.location, false);
    text_row(ui, tl!("Notes"), &mut form.notes, true);
    reminders(ui, &mut form.reminders);
    ui.add_space(4.0);
    let name = ui.label(tl!("Repeat"));
    let combo = egui::ComboBox::from_id_salt("repeat").selected_text(repeat_text(&form.repeat)).width(220.0).show_ui(ui, |ui| {
        for choice in Repeat::SIMPLE {
            let on = form.repeat == choice;
            if ui.selectable_label(on, repeat_text(&choice)).clicked() {
                form.repeat = choice;
            }
        }
    });
    combo.response.labelled_by(name.id);
    calendar_row(app, ui, &mut form.cal, form.original.is_some());
    show_error(ui, form.error);
    submit
}

fn reminders(ui: &mut egui::Ui, list: &mut Vec<i32>) {
    ui.add_space(4.0);
    let title = ui.label(tl!("Reminders"));
    let mut remove = None;
    for (i, minutes) in list.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.label(reminder_text(*minutes));
            if ui.small_button("x").on_hover_text(tl!("Remove")).clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        list.remove(i);
    }
    let combo = egui::ComboBox::from_id_salt("add-reminder").selected_text(tl!("Add a reminder")).width(220.0).show_ui(ui, |ui| {
        for preset in REMINDER_PRESETS {
            if !list.contains(&preset) && ui.selectable_label(false, reminder_text(preset)).clicked() {
                list.push(preset);
            }
        }
    });
    combo.response.labelled_by(title.id);
}
