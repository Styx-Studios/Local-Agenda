//! Conflicts: items a sync tool kept two copies of. Both versions show side by side with what
//! differs readable at a glance; "Keep this one" settles it (the other goes to the trash).

use localagenda_core::{Conflict, ConflictKind};

use super::trash::summary;
use crate::app::LocalApp;
use crate::worker::Cmd;
use crate::{i18n, tl};

fn kind_text(kind: ConflictKind) -> &'static str {
    match kind {
        ConflictKind::Syncthing => tl!("Syncthing conflict copy"),
        ConflictKind::OneDrive => tl!("OneDrive conflict copy"),
        ConflictKind::Generic => tl!("Conflict copy"),
        ConflictKind::SameUid => tl!("Two files with the same id"),
    }
}

pub fn show(app: &mut LocalApp, ui: &mut egui::Ui) {
    let mut keep: Option<(std::path::PathBuf, Conflict, String)> = None;
    let mut any = false;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        for cal in app.visible() {
            let Some(snapshot) = app.store.slots[cal].snapshot.as_ref() else { continue };
            for conflict in &snapshot.loaded.conflicts {
                any = true;
                ui.add_space(8.0);
                ui.strong(format!("{} - {}", app.name_of(cal), kind_text(conflict.kind)));
                for version in &conflict.versions {
                    ui.horizontal(|ui| {
                        let suggested = version.file == conflict.suggested;
                        if ui.add_enabled(!app.is_read_only(cal), egui::Button::new(tl!("Keep this one"))).clicked() {
                            keep = Some((app.store.slots[cal].path.clone(), conflict.clone(), version.file.clone()));
                        }
                        ui.vertical(|ui| {
                            ui.label(summary(&version.item, app.zone));
                            let sequence = i18n::tr_fmt(
                                "{file}, revision {n}",
                                &[("file", version.file.as_str()), ("n", &sequence_of(&version.item).to_string())],
                            );
                            ui.weak(if suggested { format!("{sequence} ({})", tl!("suggested")) } else { sequence });
                        });
                    });
                }
            }
        }
        if !any {
            ui.add_space(12.0);
            ui.weak(tl!("No conflicts."));
        }
    });
    if let Some((path, conflict, keep)) = keep {
        app.send(Cmd::Resolve { path, conflict: Box::new(conflict), keep });
    }
}

fn sequence_of(item: &localagenda_core::Item) -> u32 {
    match item {
        localagenda_core::Item::Event(e) => e.sequence,
        localagenda_core::Item::Task(t) => t.sequence,
    }
}
