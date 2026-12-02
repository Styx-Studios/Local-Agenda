//! Yes or no questions: removing a folder from the list, emptying the trash.

use std::path::Path;

use super::{Outcome, buttons, frame};
use crate::app::LocalApp;
use crate::worker::Cmd;
use crate::{i18n, tl};

pub fn remove(app: &mut LocalApp, ctx: &egui::Context, path: &Path) -> Outcome {
    let name = app.store.index_of(path).map(|i| app.name_of(i)).unwrap_or_default();
    let outcome = frame(
        ctx,
        tl!("Remove from the list"),
        |ui| {
            ui.label(i18n::tr_fmt("Remove {name} from the list? The folder and its files stay where they are.", &[("name", name.as_str())]));
        },
        |ui| buttons(ui, tl!("Remove"), true),
    );
    if outcome == Outcome::Accept {
        app.prefs.calendars.retain(|p| p != path);
        if app.prefs.selected.as_deref() == Some(path) {
            app.prefs.selected = None;
        }
        app.store.remove(path);
    }
    outcome
}

pub fn empty_trash(app: &mut LocalApp, ctx: &egui::Context, path: &Path) -> Outcome {
    let outcome = frame(
        ctx,
        tl!("Empty the trash"),
        |ui| {
            ui.label(tl!("Delete everything in this trash for good? This cannot be undone."));
        },
        |ui| buttons(ui, tl!("Empty the trash"), true),
    );
    if outcome == Outcome::Accept {
        app.send(Cmd::EmptyTrash(path.to_path_buf()));
    }
    outcome
}
