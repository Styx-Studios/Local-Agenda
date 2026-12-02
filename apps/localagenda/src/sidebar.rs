//! The calendar list on the left: "All calendars" and one row per folder, one selected at a time
//! (what the views show), with Tasks, Trash and Conflicts one click away. A row's menu renames,
//! recolors, removes from the list or reveals problems.

use crate::app::{LocalApp, Page, PickFor};
use crate::dialogs::{CalForm, Dialog};
use crate::{i18n, tl};

pub fn show(app: &mut LocalApp, ui: &mut egui::Ui) {
    egui::Panel::left("calendars").default_size(210.0).size_range(160.0..=320.0).show(ui, |ui| {
        ui.add_space(6.0);
        ui.strong(tl!("Calendars"));
        ui.add_space(4.0);
        let selected = app.selected();
        if ui.selectable_label(selected.is_none() && app.page == Page::Calendar, tl!("All calendars")).clicked() {
            app.prefs.selected = None;
            app.page = Page::Calendar;
        }
        egui::ScrollArea::vertical().max_height((ui.available_height() - 110.0).max(60.0)).show(ui, |ui| {
            for index in 0..app.store.slots.len() {
                row(app, ui, index, selected == Some(index));
            }
        });
        ui.add_space(6.0);
        footer(app, ui);
    });
}

fn row(app: &mut LocalApp, ui: &mut egui::Ui, index: usize, selected: bool) {
    let path = app.store.slots[index].path.clone();
    let color = app.color_of(index);
    let name = app.name_of(index);
    let (loading, failed) = (app.store.slots[index].loading, app.store.slots[index].error.clone());
    let response = ui
        .horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
            ui.painter().circle_filled(dot.center(), 5.0, color);
            let label = ui.selectable_label(selected, egui::RichText::new(&name));
            if loading {
                ui.spinner();
            }
            label
        })
        .inner;
    let response = match &failed {
        Some(reason) => response.on_hover_text(i18n::tr_fmt("This folder could not be read: {reason}", &[("reason", reason.as_str())])),
        None => response.on_hover_text(path.display().to_string()),
    };
    if response.clicked() {
        app.prefs.selected = Some(path.clone());
        app.page = Page::Calendar;
    }
    response.context_menu(|ui| {
        if ui.button(tl!("Rename or recolor...")).clicked() {
            app.dialog = Dialog::Calendar(CalForm::edit(path.clone(), name.clone(), color));
            ui.close();
        }
        if ui.button(tl!("Remove from the list")).clicked() {
            app.dialog = Dialog::Remove(path.clone());
            ui.close();
        }
    });
}

fn footer(app: &mut LocalApp, ui: &mut egui::Ui) {
    ui.separator();
    let conflicts: usize = app.store.slots.iter().filter_map(|s| s.snapshot.as_ref()).map(|s| s.loaded.conflicts.len()).sum();
    let conflict_label =
        if conflicts > 0 { i18n::tr_fmt("Conflicts ({count})", &[("count", &conflicts.to_string())]) } else { tl!("Conflicts").to_string() };
    for (page, label) in [(Page::Tasks, tl!("Tasks").to_string()), (Page::Trash, tl!("Trash").to_string()), (Page::Conflicts, conflict_label)] {
        if ui.selectable_label(app.page == page, label).clicked() {
            app.page = page;
        }
    }
    ui.separator();
    if ui.button(tl!("New calendar...")).clicked() {
        app.dialog = Dialog::Calendar(CalForm::new_calendar());
    }
    let can_pick = !app.pickers.busy();
    if ui.add_enabled(can_pick, egui::Button::new(tl!("Add a calendar folder..."))).clicked() {
        app.pick_for = Some(PickFor::Add);
        app.pickers.ask_folder(ui.ctx(), tl!("Add a calendar folder..."), None);
    }
}
