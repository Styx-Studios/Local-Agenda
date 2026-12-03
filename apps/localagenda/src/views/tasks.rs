//! Tasks: the tasks of the visible calendars in groups (Overdue, Today, Upcoming, No date, Done).
//! The checkbox finishes or reopens a task; a click on its title opens the editor.

use localagenda_core::{Item, Task, query};

use crate::app::LocalApp;
use crate::draft::TaskForm;
use crate::taskgroups::{Group, group_of};
use crate::worker::Cmd;
use crate::{clock, dialogs, i18n, tl};

enum Action {
    Toggle(usize, Box<Task>),
    Edit(usize, Box<Task>),
}

fn group_name(group: Group) -> &'static str {
    match group {
        Group::Overdue => tl!("Overdue"),
        Group::Today => tl!("Today"),
        Group::Upcoming => tl!("Upcoming"),
        Group::NoDate => tl!("No date"),
        Group::Done => tl!("Done"),
    }
}

pub fn show(app: &mut LocalApp, ui: &mut egui::Ui) {
    if app.store.slots.is_empty() {
        ui.add_space(12.0);
        ui.weak(tl!("Add or create a calendar to keep tasks in it."));
        return;
    }
    if ui.button(tl!("New task")).clicked() {
        dialogs::new_task(app);
    }
    let mut rows: Vec<(usize, Task)> = Vec::new();
    for cal in app.visible() {
        rows.extend(query::tasks(app.store.items(cal), true, app.zone).into_iter().map(|t| (cal, t)));
    }
    let mut action = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        for group in Group::ORDER {
            let members: Vec<&(usize, Task)> = rows.iter().filter(|(_, t)| group_of(t, app.today, app.zone) == group).collect();
            if members.is_empty() {
                continue;
            }
            let title = i18n::tr_fmt("{group} ({count})", &[("group", group_name(group)), ("count", &members.len().to_string())]);
            let header =
                egui::CollapsingHeader::new(egui::RichText::new(title).strong()).id_salt(("tasks", group as u8)).default_open(group != Group::Done);
            header.show(ui, |ui| {
                for (cal, task) in members {
                    row(app, ui, *cal, task, &mut action);
                }
            });
        }
        if rows.is_empty() {
            ui.add_space(12.0);
            ui.weak(tl!("No tasks yet."));
        }
    });
    match action {
        Some(Action::Toggle(cal, task)) => toggle(app, cal, &task),
        Some(Action::Edit(cal, task)) => dialogs::edit_task(app, cal, &task),
        None => {}
    }
}

fn row(app: &LocalApp, ui: &mut egui::Ui, cal: usize, task: &Task, action: &mut Option<Action>) {
    ui.horizontal(|ui| {
        let mut done = task.done;
        let check = ui.add_enabled(!app.is_read_only(cal), egui::Checkbox::without_text(&mut done));
        check.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, task.done, &task.title));
        if check.on_hover_text(tl!("Done")).changed() {
            *action = Some(Action::Toggle(cal, Box::new(task.clone())));
        }
        let (dot, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
        ui.painter().circle_filled(dot.center(), 4.0, app.color_of(cal));
        let mut text = egui::RichText::new(&task.title);
        if task.done {
            text = text.strikethrough().weak();
        }
        if ui.add(egui::Label::new(text).sense(egui::Sense::click())).clicked() {
            *action = Some(Action::Edit(cal, Box::new(task.clone())));
        }
        if let Some(due) = &task.due {
            ui.weak(clock::short_date(due.in_zone(app.zone).date()));
        }
        if let Some(who) = &task.origin {
            ui.colored_label(ui.visuals().hyperlink_color, i18n::tr_fmt("Created by {origin}", &[("origin", who.as_str())]));
        }
    });
}

/// Finishes or reopens a task through the same form the editor uses.
fn toggle(app: &mut LocalApp, cal: usize, task: &Task) {
    let mut form = TaskForm::from_task(cal, task, app.zone);
    form.done = !task.done;
    let Ok(changed) = form.build(app.zone) else { return };
    if let Some(slot) = app.store.slots.get(cal) {
        let path = slot.path.clone();
        app.send(Cmd::Save { path, item: Box::new(Item::Task(changed)) });
    }
}
