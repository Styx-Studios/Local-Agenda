//! The line at the bottom: a failed change, or what just happened with an "Undo" (an item sent to
//! the trash). It shows only when it has something to say.

use std::time::{Duration, Instant};

use crate::app::{LocalApp, Toast, Undo};
use crate::worker::{BatchKind, Cmd};
use crate::{i18n, tl};

/// How long a toast stays.
const TOAST_FOR: Duration = Duration::from_secs(10);

impl LocalApp {
    pub fn toast(&mut self, text: String, undo: Option<Undo>) {
        self.toast = Some(Toast { text, undo, until: Instant::now() + TOAST_FOR });
    }
}

/// Whether the bar offers something to undo (Edit > Undo is enabled only then).
pub fn can_undo(app: &LocalApp) -> bool {
    app.toast.as_ref().is_some_and(|t| t.undo.is_some())
}

/// Brings back what the bar offers to undo (its button, or Ctrl+Z / Cmd+Z); nothing when it offers
/// nothing.
pub fn undo(app: &mut LocalApp) {
    match app.toast.as_ref().and_then(|t| t.undo.clone()) {
        Some(Undo::Restore(path, file)) => {
            app.toast = None;
            app.send(Cmd::Restore { path, file });
        }
        Some(Undo::Batch(_)) => undo_ai(app),
        None => {}
    }
}

/// Takes back the AI's last applied batch, in one step (the bar's Undo, Ctrl+Z, or the chat's
/// own Undo). Nothing when there is none.
pub fn undo_ai(app: &mut LocalApp) {
    let Some(changes) = app.ai.applied.take() else { return };
    if app.toast.as_ref().is_some_and(|t| matches!(t.undo, Some(Undo::Batch(_)))) {
        app.toast = None;
    }
    app.send(Cmd::Batch { changes, kind: BatchKind::Undo });
}

/// Turns the trash notice the worker left into a toast with "Undo".
pub fn take_notices(app: &mut LocalApp) {
    if let Some(t) = app.store.last_trashed.take() {
        let text = i18n::tr_fmt("Moved to the trash: {title}", &[("title", t.title.as_str())]);
        app.toast(text, Some(Undo::Restore(t.path, t.trashed)));
    }
    if let Some(applied) = app.store.last_applied.take() {
        let done = applied.done.to_string();
        match applied.kind {
            BatchKind::Ai if applied.done == 0 => app.toast(tl!("None of the AI's changes could be applied.").to_string(), None),
            BatchKind::Ai => {
                let text = i18n::tr_fmt("The AI's changes were applied: {count}", &[("count", done.as_str())]);
                let undo = (!applied.undo.is_empty()).then(|| Undo::Batch(applied.undo.clone()));
                app.ai.applied = (!applied.undo.is_empty()).then_some(applied.undo);
                app.toast(text, undo);
            }
            BatchKind::Undo => app.toast(i18n::tr_fmt("The AI's changes were undone: {count}", &[("count", done.as_str())]), None),
        }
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
