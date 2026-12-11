//! The suite's controls in Local Agenda: the buttons at the right of the top bar (search, theme,
//! gear), the theme mode, and the command palette that lists what the menus do.

use craft_icons::{Icon, ThemeMode};
use craft_palette::Command;
use craft_update::updater::Status;

use crate::app::{LocalApp, Page, PickFor};
use crate::dialogs::{self, Dialog};
use crate::nav::{Go, key_text};
use crate::range::View;
use crate::{i18n, tl};

/// egui's preference for a mode: Automatic stays automatic (egui follows the OS).
pub fn preference(mode: ThemeMode) -> egui::ThemePreference {
    match mode {
        ThemeMode::System => egui::ThemePreference::System,
        ThemeMode::Light => egui::ThemePreference::Light,
        ThemeMode::Dark => egui::ThemePreference::Dark,
    }
}

/// A mode's name in the interface language.
pub fn mode_name(mode: ThemeMode) -> &'static str {
    match mode {
        ThemeMode::System => tl!("Automatic"),
        ThemeMode::Light => tl!("Light"),
        ThemeMode::Dark => tl!("Dark"),
    }
}

fn palette_shortcut(ctx: &egui::Context) -> String {
    ctx.format_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::K))
}

impl LocalApp {
    /// Switches the theme mode: applied now, saved with the preferences.
    pub fn set_mode(&mut self, ctx: &egui::Context, mode: ThemeMode) {
        self.prefs.theme = mode.id().to_string();
        ctx.set_theme(preference(mode));
    }

    /// The suite's controls at the right of the top bar. Called inside a right-to-left layout, so
    /// the gear is drawn first and ends up rightmost, then the theme, the AI, then the search.
    pub fn shell_buttons(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        if craft_icons::ui::button(ui, Icon::Settings, tl!("Settings")).clicked() {
            self.dialog = Dialog::Settings;
        }
        ui.add_space(6.0);
        let mut mode = self.prefs.mode();
        let tooltip = i18n::tr_fmt("Theme: {mode}", &[("mode", mode_name(mode))]);
        if craft_icons::ui::theme_button(ui, &mut mode, &tooltip) {
            self.set_mode(ui.ctx(), mode);
        }
        ui.add_space(6.0);
        if craft_icons::ui::button(ui, Icon::Ai, tl!("AI chat")).clicked() {
            self.toggle_ai();
        }
        ui.add_space(6.0);
        let search = i18n::tr_fmt("Search commands ({shortcut})", &[("shortcut", &palette_shortcut(ui.ctx()))]);
        if craft_icons::ui::button(ui, Icon::Search, &search).clicked() {
            self.palette.open();
        }
    }

    /// What the palette lists: the menus' commands, with their group and key.
    pub fn commands(&self, ctx: &egui::Context) -> Vec<Command> {
        let (file, edit, view, settings, help) = (tl!("File"), tl!("Edit"), tl!("View"), tl!("Settings"), tl!("Help"));
        let mut list = vec![
            Command::new("file.new_event", tl!("New event"), file).shortcut(key_text(Go::New)),
            Command::new("file.new_task", tl!("New task"), file),
            Command::new("file.new_calendar", tl!("New calendar..."), file),
            Command::new("file.add_folder", tl!("Add a calendar folder..."), file).enabled(!self.pickers.busy()),
            Command::new("file.subscribe", tl!("Subscribe to a calendar by link..."), file),
            Command::new("file.reminders", tl!("Reminders..."), file),
        ];
        let undo =
            Command::new("edit.undo", tl!("Undo"), edit).shortcut(ctx.format_shortcut(&crate::nav::UNDO)).enabled(crate::status::can_undo(self));
        list.push(undo);
        for v in View::ALL {
            list.push(Command::new(format!("view.{}", v.id()), crate::nav::view_name(v), view).shortcut(key_text(Go::View(v))));
        }
        list.extend([
            Command::new("view.tasks", tl!("Tasks"), view).shortcut(key_text(Go::Tasks)),
            Command::new("view.trash", tl!("Trash"), view),
            Command::new("view.conflicts", tl!("Conflicts"), view),
            Command::new("view.today", tl!("Today"), view).shortcut(key_text(Go::Today)),
            Command::new("view.sidebar", tl!("Show the calendar list"), view),
            Command::new("view.week_sunday", tl!("Week starts on Sunday"), view),
            Command::new("settings.open", tl!("Settings"), settings),
            Command::new("ai.chat", tl!("AI chat"), tl!("AI")),
            Command::new("ai.connections", tl!("AI connections"), tl!("AI")),
        ]);
        for mode in ThemeMode::EVERY {
            let label = i18n::tr_fmt("Theme: {mode}", &[("mode", mode_name(mode))]);
            list.push(Command::new(format!("settings.theme.{}", mode.id()), label, settings));
        }
        let checking = matches!(self.updater.status(), Status::Checking);
        list.extend([
            Command::new("help.updates", tl!("Check for Updates."), help).enabled(!checking),
            Command::new("help.about", tl!("About Local Agenda"), help),
            Command::new("file.quit", tl!("Quit Local Agenda"), file),
        ]);
        list
    }

    /// Runs what the palette picked, through the same code as the menus.
    pub fn run_command(&mut self, ctx: &egui::Context, id: &str) {
        match id {
            "file.new_event" => dialogs::new_event(self),
            "file.new_task" => dialogs::new_task(self),
            "file.new_calendar" => self.dialog = Dialog::Calendar(dialogs::CalForm::new_calendar()),
            "file.add_folder" => {
                self.pick_for = Some(PickFor::Add);
                self.pickers.ask_folder(ctx, tl!("Add a calendar folder..."), None);
            }
            "file.subscribe" => self.dialog = Dialog::Subscribe(dialogs::SubForm::new()),
            "file.reminders" => self.open_reminders(),
            "file.quit" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            "edit.undo" => crate::status::undo(self),
            "view.tasks" => self.page = Page::Tasks,
            "view.trash" => self.page = Page::Trash,
            "view.conflicts" => self.page = Page::Conflicts,
            "view.today" => {
                self.set_view(self.view);
                self.go_today();
            }
            "view.sidebar" => self.prefs.sidebar = !self.prefs.sidebar,
            "view.week_sunday" => self.prefs.week_starts_sunday = !self.prefs.week_starts_sunday,
            "settings.open" => self.dialog = Dialog::Settings,
            "ai.chat" => self.toggle_ai(),
            "ai.connections" => self.open_ai_settings(),
            "help.updates" => {
                self.about_open = true;
                self.updater.check_now(ctx);
            }
            "help.about" => self.about_open = true,
            other => {
                if let Some(mode) = other.strip_prefix("settings.theme.") {
                    self.set_mode(ctx, ThemeMode::from_id(mode));
                } else if let Some(v) = other.strip_prefix("view.").and_then(|v| View::ALL.into_iter().find(|view| view.id() == v)) {
                    self.set_view(v);
                }
            }
        }
    }

    /// Ctrl+K opens and closes the palette; when open, it runs what the user picks.
    pub fn palette_step(&mut self, ctx: &egui::Context) {
        if craft_palette::Palette::shortcut_pressed(ctx) {
            self.palette.toggle();
        }
        if !self.palette.is_open() {
            return;
        }
        let commands = self.commands(ctx);
        let labels = craft_palette::Labels { placeholder: tl!("Search commands"), empty: tl!("No command matches.") };
        if let Some(id) = self.palette.show(ctx, &labels, &commands) {
            self.run_command(ctx, &id);
        }
    }
}
