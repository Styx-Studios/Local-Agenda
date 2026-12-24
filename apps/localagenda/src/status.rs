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

/// The width of `text` in one line.
fn text_width(ui: &egui::Ui, text: &str, style: egui::TextStyle) -> f32 {
    egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, style).size().x
}

/// The width a button with `text` takes in a row, with the space beside it.
fn button_width(ui: &egui::Ui, text: &str) -> f32 {
    text_width(ui, text, egui::TextStyle::Button) + 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x
}

/// One line of text in at most `width`: cut with an ellipsis, and whole on hover and for a screen reader. Returns the
/// width it took.
fn line(ui: &mut egui::Ui, text: egui::RichText, width: f32) -> f32 {
    let line = ui.scope(|ui| {
        ui.set_max_width(width);
        ui.add(egui::Label::new(text).truncate());
    });
    line.response.rect.width()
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
            // The buttons are always in the window: the texts share what they leave.
            let mut room = ui.available_width();
            if app.store.failure.is_some() {
                room -= button_width(ui, tl!("Dismiss")) + ui.spacing().item_spacing.x;
            }
            if let Some(toast) = &app.toast {
                let undo = if toast.undo.is_some() { button_width(ui, tl!("Undo")) } else { 0.0 };
                room -= undo + button_width(ui, "x") + ui.spacing().item_spacing.x;
            }
            room = room.max(0.0);
            if let Some(reason) = &app.store.failure {
                let text = i18n::tr_fmt("Could not complete the change: {reason}", &[("reason", reason.as_str())]);
                let text = egui::RichText::new(text).color(ui.visuals().error_fg_color);
                // A long toast gets half; a short one, what it needs.
                let toast = app.toast.as_ref().map_or(0.0, |toast| text_width(ui, &toast.text, egui::TextStyle::Body).ceil());
                room -= line(ui, text, (room - toast).max(room / 2.0));
                dismiss_failure = ui.button(tl!("Dismiss")).clicked();
            }
            if let Some(toast) = &app.toast {
                line(ui, egui::RichText::new(&toast.text), room);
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
