//! Trash: what was deleted from the visible calendars, with Restore, and Empty (for good, after a
//! confirmation) per calendar.

use localagenda_core::{Item, Trashed, Zone};

use crate::app::LocalApp;
use crate::dialogs::Dialog;
use crate::worker::Cmd;
use crate::{clock, i18n, tl};

/// One line about an item: its title and, for an event, when; for a task, its due date.
pub fn summary(item: &Item, zone: Zone) -> String {
    match item {
        Item::Event(e) => {
            let start = e.start.in_zone(zone);
            let when = if e.start.is_date() {
                clock::short_date(start.date())
            } else {
                format!("{} {}", clock::short_date(start.date()), clock::time_text(start))
            };
            format!("{} - {}", e.title, when)
        }
        Item::Task(t) => match &t.due {
            Some(due) => {
                i18n::tr_fmt("{title} - due {date}", &[("title", t.title.as_str()), ("date", clock::short_date(due.in_zone(zone).date()).as_str())])
            }
            None => t.title.clone(),
        },
    }
}

pub fn show(app: &mut LocalApp, ui: &mut egui::Ui) {
    let mut restore: Option<(std::path::PathBuf, String)> = None;
    let mut empty: Option<std::path::PathBuf> = None;
    let mut any = false;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        for cal in app.visible() {
            let Some(snapshot) = app.store.slots[cal].snapshot.as_ref() else { continue };
            if snapshot.trash.is_empty() {
                continue;
            }
            any = true;
            let path = app.store.slots[cal].path.clone();
            let read_only = app.is_read_only(cal);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.strong(app.name_of(cal));
                if ui.add_enabled(!read_only, egui::Button::new(tl!("Empty the trash"))).clicked() {
                    empty = Some(path.clone());
                }
            });
            for trashed in &snapshot.trash {
                ui.add_enabled_ui(!read_only, |ui| row(app, ui, trashed, &path, &mut restore));
            }
        }
        if !any {
            ui.add_space(12.0);
            ui.weak(tl!("The trash is empty."));
        }
    });
    if let Some((path, file)) = restore {
        app.send(Cmd::Restore { path, file });
    }
    if let Some(path) = empty {
        app.dialog = Dialog::EmptyTrash(path);
    }
}

fn row(app: &LocalApp, ui: &mut egui::Ui, trashed: &Trashed, path: &std::path::Path, restore: &mut Option<(std::path::PathBuf, String)>) {
    ui.horizontal(|ui| {
        if ui.button(tl!("Restore")).clicked() {
            *restore = Some((path.to_path_buf(), trashed.file.clone()));
        }
        let text = match &trashed.item {
            Some(item) => summary(item, app.zone),
            None => trashed.file.clone(),
        };
        ui.label(text);
    });
}
