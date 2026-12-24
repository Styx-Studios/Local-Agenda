//! The window: [`eframe::App`] for [`LocalApp`], composing the panels each frame.

use craft_update::updater::Updater;

use crate::app::{LocalApp, Page, PickFor};
use crate::dialogs::{self, Dialog};
use crate::pickers::Picked;
use crate::{nav, sidebar, status, views};

impl LocalApp {
    /// What the folder picker answered: a folder to list, or the folder of a new calendar.
    fn picked(&mut self, path: std::path::PathBuf) {
        match self.pick_for.take() {
            Some(PickFor::Add) => {
                if !self.prefs.calendars.contains(&path) {
                    self.prefs.calendars.push(path.clone());
                }
                self.store.add(path);
            }
            Some(PickFor::NewCalendar) => {
                if let Dialog::Calendar(form) = &mut self.dialog {
                    form.folder = Some(path);
                }
            }
            Some(PickFor::Subscription) => {
                if let Dialog::Subscribe(form) = &mut self.dialog {
                    form.folder = Some(path);
                }
            }
            None => {}
        }
    }

    /// Lists (and shows) the subscriptions the worker just made.
    pub fn list_subscribed(&mut self) {
        for path in std::mem::take(&mut self.store.subscribed) {
            if !self.prefs.calendars.contains(&path) {
                self.prefs.calendars.push(path.clone());
            }
            self.store.add(path.clone());
            self.prefs.selected = Some(path);
        }
    }

    /// Everything that is not drawing: replies from the calendar thread, the folder watch, the
    /// clock, the preferences.
    pub fn logic_step(&mut self, ctx: &egui::Context) {
        self.updater.check_at_start(ctx);
        self.updater.tick(ctx);
        self.store.poll();
        self.list_subscribed();
        self.ai_tick(ctx);
        for picked in self.pickers.take() {
            let Picked::Folder(path) = picked;
            self.picked(path);
        }
        let focus_now = ctx.input(|i| i.viewport().focused).unwrap_or(true);
        self.store.check(focus_now && !self.had_focus);
        self.had_focus = focus_now;
        self.today = crate::clock::today(self.zone);
        self.reminders.step(&self.store, &self.prefs.ring, &self.prefs.language, self.zone);
        let viewport = ctx.input(|i| i.viewport().clone());
        self.track_window(&viewport);
        self.step_old_agent(viewport.close_requested());
        self.save_prefs();
        // While an old agent is being stopped, look again each second.
        let again = if self.old_agent.is_some() { 1 } else { 5 };
        ctx.request_repaint_after(std::time::Duration::from_secs(again));
    }

    pub fn draw(&mut self, ui: &mut egui::Ui) {
        match self.frame.clone() {
            craft_window::Frame::App(layout) => self.header_bar(ui, &layout),
            // The desktop draws the frame; the menus still need a strip inside the window.
            craft_window::Frame::Desktop => {
                egui::Panel::top("menu_bar").show(ui, |ui| self.menus(ui));
            }
        }
        nav::toolbar(self, ui);
        status::bar(self, ui);
        if self.prefs.sidebar {
            sidebar::show(self, ui);
        }
        crate::ai::chat_panel(self, ui);
        egui::CentralPanel::default_margins().show(ui, |ui| match self.page {
            Page::Calendar => views::calendar(self, ui),
            Page::Tasks => views::tasks(self, ui),
            Page::Trash => views::trash(self, ui),
            Page::Conflicts => views::conflicts(self, ui),
        });
        self.palette_step(ui.ctx());
        nav::shortcuts(self, ui.ctx());
        dialogs::show(self, ui.ctx());
        crate::ai::settings_dialog(self, ui.ctx());
        if self.about_open {
            self.about(ui);
        }
        // The update prompt and its progress, drawn last so it sits above the window's content.
        self.update_step(ui.ctx(), Updater::show_if);
    }
}

impl eframe::App for LocalApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.logic_step(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }

    fn on_session_end(&mut self, ending: &eframe::SessionEnding) {
        match ending.phase {
            // `Ending` may come without a `Query`, and later than changes made since.
            eframe::SessionEndPhase::Query | eframe::SessionEndPhase::Ending => self.save_for_session_end(),
            eframe::SessionEndPhase::Cancelled => {}
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_before_exit();
    }
}
