//! A calendar folder is read and each view draws it.

use egui_kittest::kittest::Queryable;

use super::{app_with, fixture, harness, shot};
use crate::range::View;

#[test]
fn every_view_renders_the_folder() {
    let dir = fixture("smoke-views");
    for view in View::ALL {
        let mut app = app_with("smoke-views", &[&dir]);
        assert_eq!(app.store.items(0).len(), 7, "five events and two tasks are read");
        app.set_view(view);
        let mut harness = harness(app, 1100.0, 700.0);
        harness.run_steps(3);
        shot(&mut harness, &format!("view-{}", view.id()));
    }
}

#[test]
fn the_views_show_the_events_of_their_range() {
    let dir = fixture("smoke-entries");
    let mut app = app_with("smoke-entries", &[&dir]);
    app.set_view(View::Day);
    assert_eq!(app.entries().len(), 3);
    app.set_view(View::Week);
    assert_eq!(app.entries().len(), 5);
    app.set_view(View::Month);
    assert_eq!(app.entries().len(), 5);
    app.date = chrono::NaiveDate::from_ymd_opt(2027, 3, 1).unwrap_or_default();
    assert!(app.entries().is_empty());
}

#[test]
fn no_calendar_shows_the_welcome() {
    let app = app_with("smoke-welcome", &[]);
    let mut harness = harness(app, 900.0, 600.0);
    harness.run_steps(2);
    shot(&mut harness, "welcome");
}

#[test]
fn the_tasks_page_groups_and_a_checkbox_finishes_a_task() {
    use crate::app::Page;
    use crate::taskgroups::{Group, group_of};
    use localagenda_core::{Item, Zone};
    let dir = fixture("smoke-tasks");
    let mut app = app_with("smoke-tasks", &[&dir]);
    app.page = Page::Tasks;
    let groups: Vec<Group> =
        app.store.items(0).iter().filter_map(|i| if let Item::Task(t) = i { Some(group_of(t, app.today, Zone::UTC)) } else { None }).collect();
    assert!(groups.contains(&Group::Overdue) && groups.contains(&Group::Today));
    let mut harness = harness(app, 900.0, 600.0);
    harness.run_steps(3);
    shot(&mut harness, "tasks");
    if let Some(c) = harness.get_all_by_role(egui::Role::CheckBox).next() {
        c.click();
    }
    harness.run_steps(3);
    harness.state_mut().store.settle();
    let done = harness.state().store.items(0).iter().filter(|i| matches!(i, Item::Task(t) if t.done)).count();
    assert_eq!(done, 1, "the first checkbox finished one task");
}

#[test]
fn trash_restores_and_conflicts_settle() {
    use crate::app::Page;
    let dir = fixture("smoke-trash");
    let copy = std::fs::read_to_string(dir.join("standup.ics")).unwrap().replace("SUMMARY:Standup", "SUMMARY:Standup (laptop)");
    std::fs::write(dir.join("standup.sync-conflict-20261202-101010-ABCDEFG.ics"), copy).unwrap();
    let mut app = app_with("smoke-trash", &[&dir]);
    let conflicts = || app_conflicts(&app_with("smoke-trash-count", &[&dir]));
    assert_eq!(conflicts(), 1, "the conflict copy is found");
    app.page = Page::Conflicts;
    let mut harness = harness(app, 900.0, 600.0);
    harness.run_steps(3);
    shot(&mut harness, "conflicts");
    if let Some(b) = harness.get_all_by_label("Keep this one").next() {
        b.click();
    }
    harness.run_steps(3);
    harness.state_mut().store.settle();
    assert_eq!(app_conflicts(harness.state()), 0, "settled");
    // The losing copy sits in the trash and can be restored.
    harness.state_mut().page = Page::Trash;
    harness.run_steps(3);
    shot(&mut harness, "trash");
    harness.get_by_label("Restore").click();
    harness.run_steps(3);
    harness.state_mut().store.settle();
    assert_eq!(app_conflicts(harness.state()), 1, "restoring the copy makes the conflict again");
}

fn app_conflicts(app: &crate::app::LocalApp) -> usize {
    app.store.slots.iter().filter_map(|s| s.snapshot.as_ref()).map(|s| s.loaded.conflicts.len()).sum()
}

#[test]
fn the_smallest_window_still_draws_every_view() {
    let dir = fixture("smoke-small");
    for view in View::ALL {
        let mut app = app_with("smoke-small", &[&dir]);
        app.prefs.language = "pt-br".into();
        app.set_view(view);
        let mut harness = harness(app, 720.0, 440.0);
        harness.run_steps(3);
        shot(&mut harness, &format!("small-{}", view.id()));
    }
}
