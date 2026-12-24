//! "Subscribe to a calendar by link...": an `https://` or `webcal://` link, a name, a color, how
//! often to fetch it and the (empty) folder it lives in. The calendar is read-only; its items come
//! with the first refresh, on the subscriptions thread.

use std::path::PathBuf;

use egui::Color32;
use localagenda_core::subscribe::{DEFAULT_REFRESH_MINUTES, subscription_url};

use super::calendar::color_row;
use super::{Outcome, buttons, frame};
use crate::app::{LocalApp, PickFor};
use crate::colors::{PALETTE, parse_hex, to_hex};
use crate::tl;
use crate::worker::Cmd;

/// The intervals offered, in minutes.
pub const INTERVALS: [u32; 4] = [60, DEFAULT_REFRESH_MINUTES, 12 * 60, 24 * 60];

pub struct SubForm {
    pub url: String,
    pub name: String,
    pub color: Color32,
    pub refresh_minutes: u32,
    pub folder: Option<PathBuf>,
    /// The link was refused when "Subscribe" was pressed.
    pub bad_link: bool,
    fresh: bool,
}

impl SubForm {
    pub fn new() -> SubForm {
        SubForm {
            url: String::new(),
            name: String::new(),
            color: parse_hex(PALETTE[3 % PALETTE.len()]).unwrap_or(Color32::GRAY),
            refresh_minutes: DEFAULT_REFRESH_MINUTES,
            folder: None,
            bad_link: false,
            fresh: true,
        }
    }

    /// Whether something was typed or chosen since it opened.
    pub fn has_draft(&self) -> bool {
        let new = SubForm::new();
        self.folder.is_some() || (&self.url, &self.name, self.color, self.refresh_minutes) != (&new.url, &new.name, new.color, new.refresh_minutes)
    }

    fn complete(&self) -> bool {
        !self.url.trim().is_empty() && !self.name.trim().is_empty() && self.folder.is_some()
    }
}

pub fn interval_text(minutes: u32) -> &'static str {
    match minutes {
        60 => tl!("Every hour"),
        720 => tl!("Every 12 hours"),
        1440 => tl!("Every day"),
        _ => tl!("Every 6 hours"),
    }
}

pub fn show(app: &mut LocalApp, ctx: &egui::Context, form: &mut SubForm) -> Outcome {
    let busy = app.pickers.busy();
    let complete = form.complete();
    let mut choose = false;
    let outcome = frame(
        ctx,
        tl!("Subscribe to a calendar"),
        |ui| {
            let label = ui.label(tl!("Link (https:// or webcal://)"));
            let link = ui.add(egui::TextEdit::singleline(&mut form.url).hint_text("webcal://").desired_width(f32::INFINITY)).labelled_by(label.id);
            if form.fresh {
                link.request_focus();
                form.fresh = false;
            }
            if link.changed() {
                form.bad_link = false;
            }
            if form.bad_link {
                ui.colored_label(ui.visuals().error_fg_color, tl!("Use an https:// or webcal:// link. Plain http:// is refused."));
            }
            ui.add_space(6.0);
            let name = ui.label(tl!("Name"));
            ui.add(egui::TextEdit::singleline(&mut form.name).desired_width(f32::INFINITY)).labelled_by(name.id);
            ui.add_space(6.0);
            color_row(ui, &mut form.color);
            ui.add_space(6.0);
            let every = ui.label(tl!("Refresh"));
            let combo =
                egui::ComboBox::from_id_salt("refresh-every").selected_text(interval_text(form.refresh_minutes)).width(220.0).show_ui(ui, |ui| {
                    for minutes in INTERVALS {
                        ui.selectable_value(&mut form.refresh_minutes, minutes, interval_text(minutes));
                    }
                });
            combo.response.labelled_by(every.id);
            ui.add_space(6.0);
            ui.label(tl!("Folder (an empty one)"));
            match &form.folder {
                Some(path) => ui.label(path.display().to_string()),
                None => ui.weak(tl!("No folder chosen yet")),
            };
            choose = ui.add_enabled(!busy, egui::Button::new(tl!("Choose a folder."))).clicked();
            ui.add_space(4.0);
            ui.weak(tl!("The calendar is read-only. Local Agenda fetches the link only for this subscription, over a secure connection."));
        },
        |ui| buttons(ui, tl!("Subscribe"), complete),
    );
    if choose {
        app.pick_for = Some(PickFor::Subscription);
        app.pickers.ask_folder(ctx, tl!("Choose a folder."), None);
    }
    if outcome != Outcome::Accept || !form.complete() {
        return outcome;
    }
    let (Ok(url), Some(path)) = (subscription_url(&form.url), form.folder.clone()) else {
        form.bad_link = true;
        return Outcome::Open;
    };
    // Listed once the worker made it (a folder that already holds items is refused, not listed).
    let (name, color) = (form.name.trim().to_string(), Some(to_hex(form.color)));
    app.send(Cmd::Subscribe { path, name, color, url, refresh_minutes: form.refresh_minutes });
    outcome
}
