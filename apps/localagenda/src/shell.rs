//! The frame the suite shares: the menu bar, the app-drawn header bar (when the desktop leaves the
//! frame to the app), the About window that fronts the update check, and the language picker.

use craft_update::updater::Status;

use crate::app::{LocalApp, Page, PickFor};
use crate::dialogs::{self, Dialog};
use crate::range::View;
use crate::suite_entry::APP;
use crate::{i18n, tl};

impl LocalApp {
    /// The menu bar: the app's commands and Help.
    pub fn menus(&mut self, ui: &mut egui::Ui) {
        let mut quit = false;
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(tl!("File"), |ui| {
                if ui.button(tl!("New event")).clicked() {
                    dialogs::new_event(self);
                    ui.close();
                }
                if ui.button(tl!("New task")).clicked() {
                    dialogs::new_task(self);
                    ui.close();
                }
                ui.separator();
                if ui.button(tl!("New calendar...")).clicked() {
                    self.dialog = Dialog::Calendar(dialogs::CalForm::new_calendar());
                    ui.close();
                }
                if ui.add_enabled(!self.pickers.busy(), egui::Button::new(tl!("Add a calendar folder..."))).clicked() {
                    self.pick_for = Some(PickFor::Add);
                    self.pickers.ask_folder(ui.ctx(), tl!("Add a calendar folder..."), None);
                    ui.close();
                }
                ui.separator();
                if ui.button(tl!("Reminders...")).clicked() {
                    self.open_reminders();
                    ui.close();
                }
                ui.separator();
                if ui.button(tl!("Quit Local Agenda")).clicked() {
                    quit = true;
                    ui.close();
                }
            });
            self.view_menu(ui);
            self.help_menu(ui);
        });
        if quit {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn view_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(tl!("View"), |ui| {
            for view in View::ALL {
                let on = self.page == Page::Calendar && self.view == view;
                if ui.selectable_label(on, crate::nav::view_name(view)).clicked() {
                    self.set_view(view);
                    ui.close();
                }
            }
            for (page, name) in [(Page::Tasks, tl!("Tasks")), (Page::Trash, tl!("Trash")), (Page::Conflicts, tl!("Conflicts"))] {
                if ui.selectable_label(self.page == page, name).clicked() {
                    self.page = page;
                    ui.close();
                }
            }
            ui.separator();
            if ui.button(tl!("Today")).clicked() {
                self.set_view(self.view);
                self.go_today();
                ui.close();
            }
            ui.checkbox(&mut self.prefs.sidebar, tl!("Show the calendar list"));
            ui.checkbox(&mut self.prefs.week_starts_sunday, tl!("Week starts on Sunday"));
            ui.separator();
            self.language_menu(ui);
        });
    }

    fn help_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(tl!("Help"), |ui| {
            if ui.button(tl!("Check for Updates.")).clicked() {
                // The outcome shows in the About window, which is where a check belongs.
                self.about_open = true;
                self.updater.check_now(ui.ctx());
                ui.close();
            }
            if ui.button(tl!("About Local Agenda")).clicked() {
                self.about_open = true;
                ui.close();
            }
        });
    }

    /// The interface language, straight from [`i18n::LANGUAGES`].
    fn language_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(tl!("Language"), |ui| {
            let current = i18n::code();
            let auto = self.prefs.language == i18n::AUTO;
            if ui.selectable_label(auto, tl!("(following the system)")).clicked() {
                self.prefs.language = i18n::AUTO.to_string();
                i18n::set_language(i18n::AUTO);
                ui.close();
            }
            for (code, name) in i18n::languages() {
                if ui.selectable_label(!auto && code == current, name).clicked() {
                    self.prefs.language = code.to_string();
                    i18n::set_lang(i18n::resolve(code));
                    ui.close();
                }
            }
        });
    }

    pub fn about(&mut self, ui: &mut egui::Ui) {
        let mut open = self.about_open;
        egui::Window::new(tl!("About Local Agenda"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ui.ctx(), |ui| {
                ui.heading(APP.name);
                ui.label(i18n::tr_fmt("version {version}", &[("version", env!("CARGO_PKG_VERSION"))]));
                ui.label(APP.tagline);
                ui.add_space(6.0);
                ui.hyperlink_to(APP.repo, APP.repo_url());
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let checking = matches!(self.updater.status(), Status::Checking);
                    if ui.add_enabled(!checking, egui::Button::new(tl!("Check for Updates."))).clicked() {
                        self.updater.check_now(ui.ctx());
                    }
                    match self.updater.status() {
                        Status::Idle => {}
                        Status::Checking => {
                            ui.spinner();
                        }
                        Status::UpToDate => {
                            ui.label(tl!("You are on the newest version."));
                        }
                        Status::Failed(reason) => {
                            ui.label(i18n::tr_fmt("checking for updates failed: {reason}", &[("reason", reason)]));
                        }
                    };
                });
            });
        self.about_open = open;
    }

    /// The app-drawn title bar, when the desktop leaves the frame to the app (GNOME on Wayland;
    /// see `craft-window`). The empty part drags the window; the buttons sit in the desktop's
    /// order, and the same strip carries the menus.
    pub fn header_bar(&mut self, ui: &mut egui::Ui, layout: &craft_window::Layout) {
        egui::Panel::top("title_bar").show(ui, |ui| {
            craft_window::title_bar::empty_area(ui, ui.max_rect());
            ui.horizontal(|ui| {
                for button in &layout.left {
                    window_button(ui, *button);
                }
                self.menus(ui);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for button in layout.right.iter().rev() {
                        window_button(ui, *button);
                    }
                });
            });
        });
    }
}

/// One window button of the app-drawn header bar.
fn window_button(ui: &mut egui::Ui, button: craft_window::Button) {
    let (label, tooltip) = match button {
        craft_window::Button::Minimize => ("-", tl!("Minimize")),
        craft_window::Button::Maximize => ("[]", tl!("Maximize")),
        craft_window::Button::Close => ("x", tl!("Close")),
    };
    if ui.button(label).on_hover_text(tooltip).clicked() {
        let command = match button {
            craft_window::Button::Minimize => egui::ViewportCommand::Minimized(true),
            craft_window::Button::Maximize => {
                let maximized = ui.input(|i| i.viewport().maximized).unwrap_or(false);
                egui::ViewportCommand::Maximized(!maximized)
            }
            craft_window::Button::Close => egui::ViewportCommand::Close,
        };
        ui.ctx().send_viewport_cmd(command);
    }
}
