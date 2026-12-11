//! One day column of the time grid: its events (side by side when they overlap), the slot under
//! them (double-click or drag to create), the drag handles and the line at the current time.

use chrono::{Datelike, Duration, NaiveDate, Timelike};
use egui::{Color32, CursorIcon, Pos2, Rect, Sense, Stroke, Vec2};

use super::drag::{Drag, Kind};
use super::grid::{Action, HOUR_H};
use super::{chip, entry_name, uid};
use crate::app::LocalApp;
use crate::clock;
use crate::entries::Entry;
use crate::layout::cascade;

/// Height of the strip at an event's bottom edge that resizes it.
const HANDLE_H: f32 = 6.0;

pub fn show(app: &LocalApp, ui: &mut egui::Ui, day: NaiveDate, col: Rect, entries: &[Entry], action: &mut Option<Action>) {
    if matches!(day.weekday(), chrono::Weekday::Sat | chrono::Weekday::Sun) {
        ui.painter().rect_filled(col, 0.0, ui.visuals().text_color().gamma_multiply(0.045));
    }
    slot(ui, day, col, action);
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
        event(app, ui, id, rect, entry, &label, action);
    }
    if day == app.today {
        let now = clock::now(app.zone);
        let y = col.top() + (now.hour() * 60 + now.minute()) as f32 / 60.0 * HOUR_H;
        let red = Color32::from_rgb(220, 38, 38);
        ui.painter().line_segment([Pos2::new(col.left(), y), Pos2::new(col.right(), y)], Stroke::new(2.0, red));
        ui.painter().circle_filled(Pos2::new(col.left(), y), 4.0, red);
    }
}

/// The empty slot under the events: double-click makes an event, a drag makes one of that length.
fn slot(ui: &mut egui::Ui, day: NaiveDate, col: Rect, action: &mut Option<Action>) {
    // A mouse gesture: the keyboard makes events with N, so the slot is not a Tab stop.
    let slot = ui.interact(col, uid(ui, ("slot", day)), Sense::CLICK | Sense::DRAG);
    if slot.double_clicked()
        && let Some(pos) = slot.interact_pointer_pos()
    {
        let minutes = (((pos.y - col.top()) / HOUR_H * 60.0) / 30.0).floor() as i64 * 30;
        let at = day.and_hms_opt(0, 0, 0).unwrap_or_default() + Duration::minutes(minutes.clamp(0, 23 * 60 + 30));
        *action = Some(Action::New(at, false));
    }
    if slot.drag_started()
        && let Some(from) = ui.input(|i| i.pointer.press_origin())
    {
        *action = Some(Action::Begin(Box::new(Drag { kind: Kind::Create, from })));
    }
    if slot.drag_stopped() {
        *action = Some(Action::Drop);
    }
}

/// An event: a click opens it, a drag moves it, a drag from its bottom edge resizes it.
fn event(app: &LocalApp, ui: &mut egui::Ui, id: egui::Id, rect: Rect, entry: &Entry, label: &str, action: &mut Option<Action>) {
    let color = app.color_of(entry.cal);
    let shown = if app.drag.as_ref().is_some_and(|d| matches!(&d.kind, Kind::Move(e) | Kind::Resize(e) if e.occ.uid == entry.occ.uid)) {
        color.gamma_multiply(0.5)
    } else {
        color
    };
    let name = entry_name(entry);
    // An event of a read-only calendar opens on a click but does not move or resize.
    if app.is_read_only(entry.cal) {
        if chip(ui, id, rect, shown, label, &name, Sense::click()).clicked() {
            *action = Some(Action::Open(Box::new(entry.clone())));
        }
        return;
    }
    let response = chip(ui, id, rect, shown, label, &name, Sense::click_and_drag());
    if response.clicked() {
        *action = Some(Action::Open(Box::new(entry.clone())));
    }
    let handle = Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - HANDLE_H), rect.right_bottom());
    // Part of the event's mouse handling, not a Tab stop of its own.
    let resize = ui.interact(handle, id.with("resize"), Sense::DRAG).on_hover_cursor(CursorIcon::ResizeVertical);
    let begin = |kind: Kind, from: Pos2| Some(Action::Begin(Box::new(Drag { kind, from })));
    if resize.drag_started() {
        *action = ui.input(|i| i.pointer.press_origin()).and_then(|from| begin(Kind::Resize(Box::new(entry.clone())), from));
    } else if response.drag_started() && !resize.dragged() {
        *action = ui.input(|i| i.pointer.press_origin()).and_then(|from| begin(Kind::Move(Box::new(entry.clone())), from));
    }
    if response.drag_stopped() || resize.drag_stopped() {
        *action = Some(Action::Drop);
    }
}
