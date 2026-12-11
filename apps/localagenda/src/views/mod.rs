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

/// A filled, rounded block of a calendar's color with a line of text, clipped to its rectangle: an
/// event. `name` is what a screen reader says (see [`entry_name`]). It takes Tab like a button, shows the
/// theme's focus ring while it has the keyboard, and Enter or Space clicks it. Returns the response.
pub fn chip(ui: &mut egui::Ui, id: egui::Id, rect: Rect, color: Color32, text: &str, name: &str, sense: Sense) -> egui::Response {
    let response = ui.interact(rect, id, sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), name));
    if response.gained_focus() {
        // Tab may land on an event scrolled out of the time grid.
        response.scroll_to_me(None);
    }
    let fill = if response.hovered() || response.has_focus() { color.gamma_multiply(0.85) } else { color };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(3), fill);
    painter.text(Pos2::new(rect.left() + 4.0, rect.center().y), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(12.0), text_on(color));
    if response.has_focus() {
        let ring = rect.expand(1.5);
        ui.painter().rect_stroke(ring, CornerRadius::same(4), ui.visuals().selection.stroke, StrokeKind::Outside);
        #[cfg(test)]
        ui.ctx().data_mut(|d| d.insert_temp(ring_id(), ring));
    }
    response.on_hover_text(text)
}

/// What a screen reader says for an event: its title and its times (`Standup, 09:00–09:30`), or
/// "All day".
pub fn entry_name(entry: &crate::entries::Entry) -> String {
    if entry.all_day() {
        format!("{}, {}", entry.occ.title, tl!("All day"))
    } else {
        format!("{}, {}–{}", entry.occ.title, crate::clock::time_text(entry.start), crate::clock::time_text(entry.end))
    }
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

/// Where the last focus ring of an event was drawn (tests check the ring is there).
#[cfg(test)]
fn ring_id() -> egui::Id {
    egui::Id::unique("localagenda-focus-ring")
}

/// Whether the last frame drew an event's focus ring.
#[cfg(test)]
pub fn focus_ring_drawn(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Rect>(ring_id())).is_some_and(|r| r.is_positive())
}
