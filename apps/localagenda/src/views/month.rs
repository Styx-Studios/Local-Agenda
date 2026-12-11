//! Month: a grid of days, each with its events as chips and "+N more" when they do not fit.
//! A click on the day number opens that day; a double-click on a day makes an event there.

use chrono::{Datelike, Weekday};
use egui::{Pos2, Rect, Sense, Vec2};

use super::{chip, day_color, entry_name, open, outline, uid};
use crate::app::LocalApp;
use crate::entries::Entry;
use crate::range::{View, month_grid};
use crate::{clock, dialogs, i18n};

const HEAD_H: f32 = 22.0;
const NUMBER_H: f32 = 22.0;
const CHIP_H: f32 = 18.0;

enum Action {
    Open(Box<Entry>),
    Day(chrono::NaiveDate),
    New(chrono::NaiveDate),
}

pub fn show(app: &mut LocalApp, ui: &mut egui::Ui) {
    let first = app.prefs.first_weekday();
    let rows = month_grid(app.date, first);
    let entries: Vec<Entry> = app.entries().to_vec();
    let rect = ui.available_rect_before_wrap();
    let col_w = rect.width() / 7.0;
    let row_h = ((rect.height() - HEAD_H) / rows.len() as f32).max(NUMBER_H + CHIP_H);
    let mut action: Option<Action> = None;
    ui.allocate_rect(Rect::from_min_size(rect.min, Vec2::new(rect.width(), HEAD_H + row_h * rows.len() as f32)), Sense::hover());
    for (c, day) in rows[0].iter().enumerate() {
        let at = Pos2::new(rect.left() + c as f32 * col_w + col_w / 2.0, rect.top() + HEAD_H / 2.0);
        let name = clock::weekday_short(day.weekday());
        ui.painter().text(at, egui::Align2::CENTER_CENTER, name, egui::FontId::proportional(12.0), ui.visuals().weak_text_color());
    }
    let anchor_month = app.date.month();
    for (r, week) in rows.iter().enumerate() {
        for (c, day) in week.iter().enumerate() {
            let cell =
                Rect::from_min_size(Pos2::new(rect.left() + c as f32 * col_w, rect.top() + HEAD_H + r as f32 * row_h), Vec2::new(col_w, row_h));
            let todays: Vec<&Entry> = entries.iter().filter(|e| e.on_day(*day)).collect();
            let muted = day.month() != anchor_month;
            cell_ui(app, ui, *day, cell, &todays, muted, &mut action);
        }
    }
    match action {
        Some(Action::Open(entry)) => open(app, &entry),
        Some(Action::Day(day)) => {
            app.date = day;
            app.set_view(View::Day);
        }
        Some(Action::New(day)) => {
            let at = day.and_hms_opt(9, 0, 0).unwrap_or_default();
            dialogs::new_event_at(app, at, false);
        }
        None => {}
    }
}

fn cell_ui(app: &LocalApp, ui: &mut egui::Ui, day: chrono::NaiveDate, cell: Rect, todays: &[&Entry], muted: bool, action: &mut Option<Action>) {
    // Double-click makes an event: a mouse gesture (the keyboard has N), so not a Tab stop.
    let background = ui.interact(cell, uid(ui, ("month-cell", day)), Sense::CLICK);
    if matches!(day.weekday(), Weekday::Sat | Weekday::Sun) {
        ui.painter().rect_filled(cell, 0.0, ui.visuals().text_color().gamma_multiply(0.045));
    }
    outline(ui, cell);
    if background.double_clicked() {
        *action = Some(Action::New(day));
    }
    let today = day == app.today;
    let number = Rect::from_min_size(cell.left_top() + Vec2::new(4.0, 2.0), Vec2::new(26.0, NUMBER_H - 4.0));
    let number_response = ui.interact(number, uid(ui, ("month-number", day)), Sense::click());
    if today {
        ui.painter().circle_filled(number.center(), 11.0, ui.visuals().hyperlink_color.gamma_multiply(0.25));
    }
    let text = day.day().to_string();
    ui.painter().text(number.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(13.0), day_color(ui, today, muted));
    if number_response.clicked() {
        *action = Some(Action::Day(day));
    }
    let room = ((cell.height() - NUMBER_H - 2.0) / (CHIP_H + 2.0)).floor().max(0.0) as usize;
    let shown = if todays.len() > room { room.saturating_sub(1) } else { todays.len() };
    for (n, entry) in todays.iter().take(shown).enumerate() {
        let top = cell.top() + NUMBER_H + n as f32 * (CHIP_H + 2.0);
        let rect = Rect::from_min_size(Pos2::new(cell.left() + 2.0, top), Vec2::new(cell.width() - 4.0, CHIP_H));
        let color = app.color_of(entry.cal);
        let label = if entry.all_day() { entry.occ.title.clone() } else { format!("{} {}", clock::time_text(entry.start), entry.occ.title) };
        let id = uid(ui, ("month-chip", day, n, &entry.occ.uid));
        if chip(ui, id, rect, if muted { color.gamma_multiply(0.6) } else { color }, &label, &entry_name(entry), Sense::click()).clicked() {
            *action = Some(Action::Open(Box::new((*entry).clone())));
        }
    }
    if todays.len() > shown {
        let rest = todays.len() - shown;
        let rect = Rect::from_min_size(
            Pos2::new(cell.left() + 2.0, cell.top() + NUMBER_H + shown as f32 * (CHIP_H + 2.0)),
            Vec2::new(cell.width() - 4.0, CHIP_H),
        );
        let more = ui.interact(rect, uid(ui, ("month-more", day)), Sense::click());
        let text = i18n::tr_fmt("+{count} more", &[("count", &rest.to_string())]);
        ui.painter().text(
            rect.left_center() + Vec2::new(4.0, 0.0),
            egui::Align2::LEFT_CENTER,
            text,
            egui::FontId::proportional(12.0),
            ui.visuals().hyperlink_color,
        );
        if more.clicked() {
            *action = Some(Action::Day(day));
        }
    }
}
