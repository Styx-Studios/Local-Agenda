//! Closing the app. The X, File > Quit, the palette's Quit and an update all close the window the same way: the frame
//! that sees the request writes the preferences (`LocalApp::logic_step`), and [`LocalApp::save_before_exit`] ends it.
//! None of them asks anything, so an update waits while something would be lost ([`LocalApp::holds_open_work`]). The end
//! of the Windows session goes another way: there is no close, only [`LocalApp::save_for_session_end`].

use std::time::{Duration, Instant};

use craft_update::updater::{Action, Updater};

use crate::app::{LocalApp, Undo};
use crate::dialogs::Dialog;

/// How long an exit waits for the changes the calendar thread still has to write (a folder on a network that does not
/// answer must not keep the process alive for ever).
const EXIT_WAIT: Duration = Duration::from_secs(5);
/// The same at each phase of the end of the session: Windows gives about 5 seconds for everything. It covers the wait
/// for the calendar thread alone. A save of the preferences has no limit of its own: it is tried once instead of
/// insisting (0.7 s) with a file that is held, but the flush of a disk that does not answer takes what it takes.
const SESSION_WAIT: Duration = Duration::from_secs(1);

impl LocalApp {
    /// The update card for this frame (`show` is [`Updater::show_if`]), and what it asks for.
    pub fn update_step(&mut self, ctx: &egui::Context, show: impl FnOnce(&mut Updater, &egui::Context, bool) -> Action) {
        let can_close = !self.holds_open_work(ctx);
        match show(&mut self.updater, ctx, can_close) {
            Action::None => {}
            Action::OpenUrl(url) => ctx.open_url(egui::OpenUrl::new_tab(url)),
            // The update is installed: close through the normal path, and the helper restarts us.
            Action::Close => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }

    /// Whether closing the app now would lose something the person started, or cut the reminders half handed to the
    /// system. Everything here ends by itself or is on the screen for the person to end: nothing that can stay for good
    /// (the undo in the chat, an answered conversation) or out of sight (a proposal in a closed panel) is in it, or an
    /// update would never install and nobody would know why. What a close loses all the same is in `AGENTS.md`.
    pub fn holds_open_work(&self, ctx: &egui::Context) -> bool {
        let editing = match &self.dialog {
            Dialog::Event(form) => form.original.is_none() || !self.is_read_only(form.cal),
            Dialog::Task(form) => form.original.is_none() || !self.is_read_only(form.cal),
            Dialog::Calendar(form) => form.has_draft(),
            Dialog::Subscribe(form) => form.has_draft(),
            // A question, or settings that apply as they are changed.
            Dialog::None | Dialog::Remove(_) | Dialog::EmptyTrash(_) | Dialog::Reminders | Dialog::Settings => false,
        };
        // Only while the button is down: a drag whose grid is no longer drawn never ends.
        let dragging = self.drag.is_some() && ctx.input(|i| i.pointer.any_down());
        // The AI's changes can only be undone here; an item in the trash can be restored at any time.
        let undo = self.toast.as_ref().is_some_and(|t| matches!(t.undo, Some(Undo::Batch(_))) && t.until > Instant::now());
        let on_its_way = self.pickers.pending() || self.store.writing() || self.reminders.delivering();
        editing || dragging || undo || on_its_way || self.ai.has_open_work()
    }

    /// The end of every close: the changes on their way are written, then the preferences.
    pub fn save_before_exit(&mut self) {
        self.finish_writes(EXIT_WAIT);
        self.save_prefs_now();
    }

    /// The Windows session is ending, and nothing else of the app may run again. The session can still go on, so
    /// nothing is put away: a form stays open (and is lost with the session, as half an edit is never written).
    pub fn save_for_session_end(&mut self) {
        let phase = Instant::now();
        self.prefs.window = Some(self.window);
        // First what takes no waiting.
        self.save_prefs_once(phase);
        self.finish_writes(SESSION_WAIT);
        // Again only when a subscription came in.
        self.save_prefs_once(phase);
    }

    fn finish_writes(&mut self, limit: Duration) {
        if !self.store.finish_writes(limit) {
            log::warn!("closing with changes the calendar thread has not written");
        }
        // A subscription just made is listed in the preferences.
        self.list_subscribed();
    }
}
