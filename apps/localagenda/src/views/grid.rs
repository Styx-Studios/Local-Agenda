//! Day and week: a time grid (one column per day), an all-day strip above it, events that overlap
//! side by side, and a line at the current time. Double-click an empty slot to make an event.

use chrono::{Datelike, Duration, NaiveDate, Timelike};
use egui::{Pos2, Rect, Sense, Stroke, Vec2};

use super::drag::{Drag, Geo};
use super::{chip, day_color, entry_name, open, outline, uid};
use crate::app::LocalApp;
use crate::entries::Entry;
use crate::{clock, dialogs};

pub const HOUR_H: f32 = 48.0;
const GUTTER: f32 = 52.0;
const HEADER_H: f32 = 40.0;
const CHIP_H: f32 = 20.0;

pub fn show(app: &mut LocalApp, ui: &mut egui::Ui) {
    let (from, to) = app.range();
    let days: Vec<NaiveDate> = (0..(to - from).num_days()).map(|i| from + Duration::days(i)).collect();
    let entries: Vec<Entry> = app.entries().to_vec();
    let col_w = ((ui.available_width() - GUTTER) / days.len() as f32).max(40.0);
    let mut action: Option<Action> = None;

    header(app, ui, &days, col_w);
    all_day_strip(app, ui, &days, &entries, col_w, &mut action);
    let offset = if app.scroll_grid { Some(start_offset(app, &days)) } else { None };
    app.scroll_grid = false;
    let mut area = egui::ScrollArea::vertical().id_salt("time-grid").auto_shrink([false, false]);
    if let Some(y) = offset {
        area = area.vertical_scroll_offset(y);
    }
    let mut geo = None;
    area.show(ui, |ui| geo = Some(body(app, ui, &days, &entries, col_w, &mut action)));
    #[cfg(test)]
    {
        app.last_geo = geo.clone();
    }
    match action {
        Some(Action::Open(entry)) => open(app, &entry),
        Some(Action::New(at, all_day)) => dialogs::new_event_at(app, at, all_day),
        Some(Action::Begin(drag)) => app.drag = Some(*drag),
        Some(Action::Drop) => {
            if let (Some(drag), Some(geo), Some(to)) = (app.drag.take(), geo, ui.input(|i| i.pointer.latest_pos())) {
                dialogs::finish_drag(app, &drag, &geo, to);
            }
        }
        None => {}
    }
    if !ui.input(|i| i.pointer.any_down()) {
        app.drag = None;
    }
}

pub enum Action {
    Open(Box<Entry>),
    New(chrono::NaiveDateTime, bool),
    /// A drag started.
    Begin(Box<Drag>),
    /// The pointer was released: finish the drag where it is now.
    Drop,
}

/// Where the grid starts scrolled: a little above now when today shows, else 07:00.
fn start_offset(app: &LocalApp, days: &[NaiveDate]) -> f32 {
    let hour = if days.contains(&app.today) { (clock::now(app.zone).hour() as f32 - 1.0).max(0.0) } else { 7.0 };
    hour * HOUR_H
}

fn header(app: &LocalApp, ui: &mut egui::Ui, days: &[NaiveDate], col_w: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), HEADER_H), Sense::hover());
    for (i, day) in days.iter().enumerate() {
        let x = rect.left() + GUTTER + i as f32 * col_w + col_w / 2.0;
        let today = *day == app.today;
        let color = day_color(ui, today, false);
        let name = clock::weekday_short(day.weekday());
        ui.painter().text(
            Pos2::new(x, rect.top() + 11.0),
            egui::Align2::CENTER_CENTER,
            name,
            egui::FontId::proportional(12.0),
            ui.visuals().weak_text_color(),
        );
        let font = egui::FontId::proportional(if today { 18.0 } else { 16.0 });
        ui.painter().text(Pos2::new(x, rect.top() + 28.0), egui::Align2::CENTER_CENTER, day.day().to_string(), font, color);
    }
}

fn all_day_strip(app: &LocalApp, ui: &mut egui::Ui, days: &[NaiveDate], entries: &[Entry], col_w: f32, action: &mut Option<Action>) {
    let rows = days.iter().map(|d| entries.iter().filter(|e| e.all_day() && e.on_day(*d)).count()).max().unwrap_or(0);
    if rows == 0 {
        ui.separator();
        return;
    }
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), rows as f32 * (CHIP_H + 2.0) + 4.0), Sense::hover());
    for (i, day) in days.iter().enumerate() {
        let left = rect.left() + GUTTER + i as f32 * col_w;
        for (n, entry) in entries.iter().filter(|e| e.all_day() && e.on_day(*day)).enumerate() {
            let chip_rect = Rect::from_min_size(Pos2::new(left + 1.0, rect.top() + 2.0 + n as f32 * (CHIP_H + 2.0)), Vec2::new(col_w - 2.0, CHIP_H));
            let id = uid(ui, ("all-day", i, n, &entry.occ.uid));
            if chip(ui, id, chip_rect, app.color_of(entry.cal), &entry.occ.title, &entry_name(entry), Sense::click()).clicked() {
                *action = Some(Action::Open(Box::new(entry.clone())));
            }
        }
    }
    ui.separator();
}

fn body(app: &LocalApp, ui: &mut egui::Ui, days: &[NaiveDate], entries: &[Entry], col_w: f32, action: &mut Option<Action>) -> Geo {
    let size = Vec2::new(ui.available_width(), 24.0 * HOUR_H);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let weak = ui.visuals().widgets.noninteractive.bg_stroke.color;
    for hour in 0..24 {
        let y = rect.top() + hour as f32 * HOUR_H;
        ui.painter().line_segment([Pos2::new(rect.left() + GUTTER - 6.0, y), Pos2::new(rect.right(), y)], Stroke::new(1.0, weak));
        if hour > 0 {
            let label = format!("{hour:02}:00");
            ui.painter().text(
                Pos2::new(rect.left() + GUTTER - 10.0, y),
                egui::Align2::RIGHT_CENTER,
                label,
                egui::FontId::proportional(11.0),
                ui.visuals().weak_text_color(),
            );
        }
    }
    for (i, day) in days.iter().enumerate() {
        let col = Rect::from_min_size(Pos2::new(rect.left() + GUTTER + i as f32 * col_w, rect.top()), Vec2::new(col_w, rect.height()));
        super::column::show(app, ui, *day, col, entries, action);
        outline(ui, col);
    }
    let geo = Geo { left: rect.left() + GUTTER, top: rect.top(), col_w, hour_h: HOUR_H, days: days.to_vec() };
    ghost(app, ui, &geo);
    geo
}

/// The outline of where a drag in progress would land.
fn ghost(app: &LocalApp, ui: &egui::Ui, geo: &Geo) {
    let (Some(drag), Some(to)) = (&app.drag, ui.input(|i| i.pointer.latest_pos())) else { return };
    let t = geo.target(drag, to);
    let x = geo.left + t.day as f32 * geo.col_w;
    let rect =
        Rect::from_min_max(Pos2::new(x, geo.top + t.start as f32 / 60.0 * HOUR_H), Pos2::new(x + geo.col_w, geo.top + t.end as f32 / 60.0 * HOUR_H));
    let accent = ui.visuals().hyperlink_color;
    ui.painter().rect(rect, 3.0, accent.gamma_multiply(0.25), Stroke::new(1.5, accent), egui::StrokeKind::Inside);
}
