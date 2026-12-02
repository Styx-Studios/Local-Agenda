//! Day and week: a time grid (one column per day), an all-day strip above it, events that overlap
//! side by side, and a line at the current time. Double-click an empty slot to make an event.

use chrono::{Datelike, Duration, NaiveDate, Timelike};
use egui::{Color32, Pos2, Rect, Sense, Stroke, Vec2};

use super::{chip, day_color, open, outline, uid};
use crate::app::LocalApp;
use crate::entries::Entry;
use crate::layout::cascade;
use crate::{clock, dialogs};

const HOUR_H: f32 = 48.0;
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
    area.show(ui, |ui| body(app, ui, &days, &entries, col_w, &mut action));
    match action {
        Some(Action::Open(entry)) => open(app, &entry),
        Some(Action::New(at, all_day)) => dialogs::new_event_at(app, at, all_day),
        None => {}
    }
}

enum Action {
    Open(Box<Entry>),
    New(chrono::NaiveDateTime, bool),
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
            if chip(ui, id, chip_rect, app.color_of(entry.cal), &entry.occ.title).clicked() {
                *action = Some(Action::Open(Box::new(entry.clone())));
            }
        }
    }
    ui.separator();
}

fn body(app: &LocalApp, ui: &mut egui::Ui, days: &[NaiveDate], entries: &[Entry], col_w: f32, action: &mut Option<Action>) {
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
        column(app, ui, *day, col, entries, action);
        outline(ui, col);
    }
}

fn column(app: &LocalApp, ui: &mut egui::Ui, day: NaiveDate, col: Rect, entries: &[Entry], action: &mut Option<Action>) {
    if matches!(day.weekday(), chrono::Weekday::Sat | chrono::Weekday::Sun) {
        ui.painter().rect_filled(col, 0.0, ui.visuals().text_color().gamma_multiply(0.045));
    }
    let slot = ui.interact(col, uid(ui, ("slot", day)), Sense::click());
    if slot.double_clicked()
        && let Some(pos) = slot.interact_pointer_pos()
    {
        let minutes = (((pos.y - col.top()) / HOUR_H * 60.0) / 30.0).floor() as i64 * 30;
        let at = day.and_hms_opt(0, 0, 0).unwrap_or_default() + Duration::minutes(minutes.clamp(0, 23 * 60 + 30));
        *action = Some(Action::New(at, false));
    }
    let timed: Vec<&Entry> = entries.iter().filter(|e| !e.all_day() && e.on_day(day)).collect();
    let spans: Vec<(i32, i32)> = timed.iter().map(|e| e.minutes_on(day)).collect();
    for p in cascade(&spans) {
        let (entry, (start, end)) = (timed[p.index], spans[p.index]);
        let width = col.width() / p.cols as f32;
        let top = col.top() + start as f32 / 60.0 * HOUR_H;
        let height = ((end - start) as f32 / 60.0 * HOUR_H - 1.0).max(14.0);
        let rect = Rect::from_min_size(Pos2::new(col.left() + p.col as f32 * width + 1.0, top), Vec2::new(width - 3.0, height));
        // Side by side the columns are narrow: the title matters more than the time.
        let label = if p.cols > 1 { entry.occ.title.clone() } else { format!("{} {}", clock::time_text(entry.start), entry.occ.title) };
        let id = uid(ui, ("event", day, p.index, &entry.occ.uid));
        if chip(ui, id, rect, app.color_of(entry.cal), &label).clicked() {
            *action = Some(Action::Open(Box::new((*entry).clone())));
        }
    }
    if day == app.today {
        let now = clock::now(app.zone);
        let y = col.top() + (now.hour() * 60 + now.minute()) as f32 / 60.0 * HOUR_H;
        let red = Color32::from_rgb(220, 38, 38);
        ui.painter().line_segment([Pos2::new(col.left(), y), Pos2::new(col.right(), y)], Stroke::new(2.0, red));
        ui.painter().circle_filled(Pos2::new(col.left(), y), 4.0, red);
    }
}
