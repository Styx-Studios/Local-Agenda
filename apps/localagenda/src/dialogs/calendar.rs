//! New calendar (a folder and a name), and a calendar's settings: name, color, read-only (writes
//! `calendar.json`).

use std::path::PathBuf;

use egui::Color32;

use super::{Outcome, buttons, frame};
use crate::app::{LocalApp, PickFor};
use crate::colors::{PALETTE, parse_hex, to_hex};
use crate::tl;
use crate::worker::Cmd;

pub struct CalForm {
    /// `Some`: renaming this folder's calendar; `None`: making a new one.
    editing: Option<PathBuf>,
    name: String,
    color: Color32,
    /// Where a new calendar is made.
    pub folder: Option<PathBuf>,
    /// Editing a calendar that is not a subscription: whether it is read-only (and was).
    read_only: Option<bool>,
    was_read_only: bool,
    /// The name and the color it opened with.
    was: (String, Color32),
}

impl CalForm {
    pub fn new_calendar() -> CalForm {
        let color = parse_hex(PALETTE[0]).unwrap_or(Color32::GRAY);
        CalForm { editing: None, name: String::new(), color, folder: None, read_only: None, was_read_only: false, was: (String::new(), color) }
    }

    /// `read_only`: `None` for a subscription (always read-only, no choice to offer).
    pub fn edit(path: PathBuf, name: String, color: Color32, read_only: Option<bool>) -> CalForm {
        let was = (name.clone(), color);
        CalForm { editing: Some(path), name, color, folder: None, read_only, was_read_only: read_only.unwrap_or(false), was }
    }

    /// Whether something was typed or chosen since it opened.
    pub fn has_draft(&self) -> bool {
        self.folder.is_some()
            || (self.name.as_str(), self.color) != (self.was.0.as_str(), self.was.1)
            || self.read_only.is_some_and(|r| r != self.was_read_only)
    }

    fn valid(&self) -> bool {
        !self.name.trim().is_empty() && (self.editing.is_some() || self.folder.is_some())
    }
}

pub fn show(app: &mut LocalApp, ctx: &egui::Context, form: &mut CalForm) -> Outcome {
    // A window's title names what it is; the "..." belongs to the menu item that opens it.
    let title = if form.editing.is_some() { tl!("Calendar settings") } else { tl!("New calendar") };
    let creating = form.editing.is_none();
    let busy = app.pickers.busy();
    let valid = form.valid();
    let mut choose = false;
    let outcome = frame(
        ctx,
        title,
        |ui| {
            let name = ui.label(tl!("Name"));
            ui.add(egui::TextEdit::singleline(&mut form.name).desired_width(f32::INFINITY)).labelled_by(name.id);
            ui.add_space(6.0);
            color_row(ui, &mut form.color);
            if let Some(read_only) = &mut form.read_only {
                ui.add_space(6.0);
                ui.checkbox(read_only, tl!("Read-only (no changes to its events and tasks)"));
            }
            if creating {
                ui.add_space(6.0);
                ui.label(tl!("Folder"));
                match &form.folder {
                    Some(path) => ui.label(path.display().to_string()),
                    None => ui.weak(tl!("No folder chosen yet")),
                };
                choose = ui.add_enabled(!busy, egui::Button::new(tl!("Choose a folder."))).clicked();
            }
        },
        |ui| buttons(ui, if creating { tl!("Create") } else { tl!("Save") }, valid),
    );
    if choose {
        app.pick_for = Some(PickFor::NewCalendar);
        app.pickers.ask_folder(ctx, tl!("Choose a folder."), None);
    }
    if outcome == Outcome::Accept && form.valid() {
        let (name, color) = (form.name.trim().to_string(), Some(to_hex(form.color)));
        match (&form.editing, &form.folder) {
            (Some(path), _) => {
                app.send(Cmd::SetInfo { path: path.clone(), name, color });
                if let Some(read_only) = form.read_only.filter(|r| *r != form.was_read_only) {
                    app.send(Cmd::SetReadOnly { path: path.clone(), read_only });
                }
            }
            (None, Some(path)) => {
                if !app.prefs.calendars.contains(path) {
                    app.prefs.calendars.push(path.clone());
                }
                app.store.add(path.clone());
                app.send(Cmd::Create { path: path.clone(), name, color });
            }
            (None, None) => {}
        }
    }
    outcome
}

/// The color swatches; a click picks one.
pub fn color_row(ui: &mut egui::Ui, picked: &mut Color32) {
    ui.label(tl!("Color"));
    ui.horizontal_wrapped(|ui| {
        for hex in PALETTE {
            let Some(color) = parse_hex(hex) else { continue };
            let (rect, response) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click());
            ui.painter().circle_filled(rect.center(), 10.0, color);
            if *picked == color {
                ui.painter().circle_stroke(rect.center(), 12.0, egui::Stroke::new(2.0, ui.visuals().text_color()));
            }
            if response.clicked() {
                *picked = color;
            }
        }
    });
}
