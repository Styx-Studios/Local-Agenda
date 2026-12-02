//! The line at the bottom: a failed change, or what just happened with an "Undo" (an item sent to
//! the trash). It shows only when it has something to say.

use std::time::{Duration, Instant};

use crate::app::{LocalApp, Toast};
use crate::worker::Cmd;
use crate::{i18n, tl};

/// How long a toast stays.
const TOAST_FOR: Duration = Duration::from_secs(10);

impl LocalApp {
    pub fn toast(&mut self, text: String, undo: Option<(std::path::PathBuf, String)>) {
        self.toast = Some(Toast { text, undo, until: Instant::now() + TOAST_FOR });
    }
}

/// Brings back what the bar offers to undo (its button, or Ctrl+Z / Cmd+Z); nothing when it offers
/// nothing.
pub fn undo(app: &mut LocalApp) {
    if let Some((path, file)) = app.toast.as_ref().and_then(|t| t.undo.clone()) {
        app.toast = None;
        app.send(Cmd::Restore { path, file });
    }
}

/// Turns the trash notice the worker left into a toast with "Undo".
pub fn take_notices(app: &mut LocalApp) {
    if let Some(t) = app.store.last_trashed.take() {
        let text = i18n::tr_fmt("Moved to the trash: {title}", &[("title", t.title.as_str())]);
        app.toast(text, Some((t.path, t.trashed)));
    }
}

pub fn bar(app: &mut LocalApp, ui: &mut egui::Ui) {
    take_notices(app);
    if app.toast.as_ref().is_some_and(|t| t.until <= Instant::now()) {
        app.toast = None;
    }
    if app.toast.is_none() && app.store.failure.is_none() {
        return;
    }
    let (mut dismiss_toast, mut dismiss_failure, mut undo_now) = (false, false, false);
    egui::Panel::bottom("status").show(ui, |ui| {
        ui.horizontal(|ui| {
            if let Some(reason) = &app.store.failure {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    i18n::tr_fmt("Could not complete the change: {reason}", &[("reason", reason.as_str())]),
                );
                dismiss_failure = ui.button(tl!("Dismiss")).clicked();
            }
            if let Some(toast) = &app.toast {
                ui.label(&toast.text);
                if toast.undo.is_some() {
                    undo_now = ui.button(tl!("Undo")).clicked();
                }
                dismiss_toast |= ui.small_button("x").on_hover_text(tl!("Dismiss")).clicked();
            }
        });
    });
    ui.ctx().request_repaint_after(Duration::from_millis(500));
    if dismiss_failure {
        app.store.failure = None;
    }
    if dismiss_toast {
        app.toast = None;
    }
    if undo_now {
        undo(app);
    }
}
