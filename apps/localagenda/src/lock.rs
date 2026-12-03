//! What the window says about a read-only calendar: a small lock drawn next to its name and the
//! reason in words (marked read-only, or a subscription with its link and when it was refreshed).

use chrono::{DateTime, Utc};
use egui::{Pos2, Rect, Stroke, Vec2};
use localagenda_core::{When, Zone};

use crate::app::LocalApp;
use crate::{clock, i18n, tl};

/// Why the calendar at `index` refuses changes, or `None` when it does not.
pub fn reason(app: &LocalApp, index: usize) -> Option<String> {
    let snapshot = app.store.slots.get(index)?.snapshot.as_ref()?;
    let Some(sub) = &snapshot.info.subscription else {
        return snapshot
            .info
            .read_only
            .then(|| tl!("Read-only: this calendar is marked read-only, so its events and tasks cannot be changed here.").to_string());
    };
    let mut lines = vec![i18n::tr_fmt("Subscribed from {url}. Read-only: it changes only when it is refreshed.", &[("url", sub.url.as_str())])];
    let status = snapshot.status.clone().unwrap_or_default();
    lines.push(match status.last_success {
        Some(secs) => i18n::tr_fmt("Last updated {when}", &[("when", &moment(secs, app.zone))]),
        None => tl!("Not updated yet").to_string(),
    });
    if let Some(why) = &status.last_error {
        lines.push(i18n::tr_fmt("The last refresh failed: {reason}", &[("reason", why.as_str())]));
    }
    Some(lines.join("\n"))
}

/// A Unix time as the user's date and time.
pub fn moment(secs: i64, zone: Zone) -> String {
    let Some(instant) = DateTime::<Utc>::from_timestamp(secs, 0) else { return String::new() };
    let local = When::from_instant(instant, zone).in_zone(zone);
    format!("{} {}", clock::short_date(local.date()), clock::time_text(local))
}

/// A small padlock in the text color, the size of a line of text.
pub fn icon(ui: &mut egui::Ui) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(12.0, 14.0), egui::Sense::hover());
    let color = ui.visuals().text_color();
    let body = Rect::from_min_size(Pos2::new(rect.left() + 1.0, rect.center().y - 1.0), Vec2::new(10.0, 7.0));
    ui.painter().rect_filled(body, 1.5, color);
    // The shackle: a half circle over the body, drawn as a short polyline.
    let (center, radius) = (Pos2::new(body.center().x, body.top()), 3.2);
    let arc: Vec<Pos2> = (0..=10)
        .map(|i| {
            let a = std::f32::consts::PI * (1.0 + i as f32 / 10.0);
            Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect();
    ui.painter().add(egui::Shape::line(arc, Stroke::new(1.6, color)));
    response
}
