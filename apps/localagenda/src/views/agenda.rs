//! The agenda: the next days as a list, a time column on the left and a color bar on each row.

use chrono::Duration;
use egui::{Rect, Sense, Vec2};

use super::{day_color, open};
use crate::app::LocalApp;
use crate::entries::Entry;
use crate::{clock, i18n, tl};

const TIME_COL: f32 = 104.0;
const ROW_H: f32 = 34.0;

pub fn show(app: &mut LocalApp, ui: &mut egui::Ui) {
    let (from, to) = app.range();
    let entries: Vec<Entry> = app.entries().to_vec();
    let today = app.today;
    let mut clicked: Option<Entry> = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let mut any = false;
        let mut day = from;
        while day < to {
            let todays: Vec<&Entry> = entries.iter().filter(|e| e.on_day(day)).collect();
            if !todays.is_empty() || day == today {
                any |= !todays.is_empty();
                ui.add_space(8.0);
                let text = egui::RichText::new(clock::long_date(day)).strong().color(day_color(ui, day == today, false));
                ui.label(text);
                if todays.is_empty() {
                    ui.weak(tl!("Nothing scheduled."));
                }
            }
            for entry in todays {
                if row(app, ui, entry, day) {
                    clicked = Some(entry.clone());
                }
            }
            day += Duration::days(1);
        }
        if !any {
            ui.add_space(12.0);
            ui.weak(i18n::tr_fmt("Nothing scheduled in the next {days} days.", &[("days", &crate::range::AGENDA_DAYS.to_string())]));
        }
    });
    if let Some(entry) = clicked {
        open(app, &entry);
    }
}

/// One entry of the list; `true` when it was clicked.
fn row(app: &LocalApp, ui: &mut egui::Ui, entry: &Entry, day: chrono::NaiveDate) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H), Sense::click());
    let painter = ui.painter_at(rect);
    if response.hovered() {
        painter.rect_filled(rect, 3.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let when = if entry.all_day() || entry.start.date() < day {
        tl!("All day").to_string()
    } else {
        format!("{} - {}", clock::time_text(entry.start), clock::time_text(entry.end))
    };
    painter.text(
        rect.left_center() + Vec2::new(4.0, 0.0),
        egui::Align2::LEFT_CENTER,
        when,
        egui::FontId::proportional(13.0),
        ui.visuals().weak_text_color(),
    );
    let bar = Rect::from_min_size(rect.left_top() + Vec2::new(TIME_COL, 4.0), Vec2::new(4.0, ROW_H - 8.0));
    painter.rect_filled(bar, 2.0, app.color_of(entry.cal));
    let title = entry.occ.title.clone();
    let x = rect.left() + TIME_COL + 12.0;
    let color = ui.visuals().text_color();
    let galley = painter.layout_no_wrap(title, egui::FontId::proportional(14.0), color);
    let width = galley.size().x;
    painter.galley(egui::pos2(x, rect.center().y - galley.size().y / 2.0), galley, color);
    let mut extra = x + width + 10.0;
    if let Some(place) = entry.occ.location.as_deref().filter(|l| !l.is_empty()) {
        let g = painter.layout_no_wrap(place.to_string(), egui::FontId::proportional(12.0), ui.visuals().weak_text_color());
        let w = g.size().x;
        painter.galley(egui::pos2(extra, rect.center().y - g.size().y / 2.0), g, ui.visuals().weak_text_color());
        extra += w + 10.0;
    }
    if let Some(who) = entry.occ.origin.as_deref() {
        let text = i18n::tr_fmt("Created by {origin}", &[("origin", who)]);
        painter.text(
            egui::pos2(extra, rect.center().y),
            egui::Align2::LEFT_CENTER,
            text,
            egui::FontId::proportional(11.0),
            ui.visuals().hyperlink_color,
        );
    }
    response.clicked()
}
