//! The pages of the central area, and the small drawing helpers they share.

mod agenda;
mod column;
mod conflicts;
pub mod drag;
mod grid;
mod month;
mod tasks;
mod trash;

use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind};

use crate::app::{LocalApp, PickFor};
use crate::colors::text_on;
use crate::dialogs::{self, CalForm, Dialog};
use crate::range::View;
use crate::tl;

pub use conflicts::show as conflicts;
pub use drag::{Drag, Geo, Kind as DragKind};
pub use tasks::show as tasks;
pub use trash::show as trash;

/// The calendar page: the agenda, day, week or month view, or a welcome when there is nothing yet.
pub fn calendar(app: &mut LocalApp, ui: &mut egui::Ui) {
    if app.store.slots.is_empty() {
        welcome(app, ui);
        return;
    }
    match app.view {
        View::Agenda => agenda::show(app, ui),
        View::Day | View::Week => grid::show(app, ui),
        View::Month => month::show(app, ui),
    }
}

fn welcome(app: &mut LocalApp, ui: &mut egui::Ui) {
    ui.add_space(24.0);
    ui.vertical_centered(|ui| {
        ui.heading(tl!("Local Agenda"));
        ui.add_space(6.0);
        ui.label(tl!("A calendar is a folder of .ics files. Make a new one, or add a folder you already have."));
        ui.add_space(12.0);
        if ui.button(tl!("New calendar...")).clicked() {
            app.dialog = Dialog::Calendar(CalForm::new_calendar());
        }
        if ui.add_enabled(!app.pickers.busy(), egui::Button::new(tl!("Add a calendar folder..."))).clicked() {
            app.pick_for = Some(PickFor::Add);
            app.pickers.ask_folder(ui.ctx(), tl!("Add a calendar folder..."), None);
        }
    });
}

/// A filled, rounded block of a calendar's color with a line of text, clipped to its rectangle.
/// Returns the click response.
pub fn chip(ui: &mut egui::Ui, id: egui::Id, rect: Rect, color: Color32, text: &str, sense: Sense) -> egui::Response {
    let response = ui.interact(rect, id, sense);
    let fill = if response.hovered() { color.gamma_multiply(0.85) } else { color };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(3), fill);
    painter.text(Pos2::new(rect.left() + 4.0, rect.center().y), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(12.0), text_on(color));
    response.on_hover_text(text)
}

/// A thin outline around `rect` in the weak line color (grid cells).
pub fn outline(ui: &egui::Ui, rect: Rect) {
    let stroke = Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color);
    ui.painter().rect_stroke(rect, CornerRadius::ZERO, stroke, StrokeKind::Inside);
}

/// Opens an occurrence (the series it belongs to) in the editor.
pub fn open(app: &mut LocalApp, entry: &crate::entries::Entry) {
    dialogs::edit_entry(app, entry);
}

/// Day-number text color: the accent for today, the normal text otherwise, weak outside the month.
pub fn day_color(ui: &egui::Ui, today: bool, muted: bool) -> Color32 {
    if today {
        ui.visuals().hyperlink_color
    } else if muted {
        ui.visuals().weak_text_color()
    } else {
        ui.visuals().text_color()
    }
}

/// A widget id made from `salt`, unique within `ui`.
pub fn uid(ui: &egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug) -> egui::Id {
    ui.make_persistent_id(salt)
}
