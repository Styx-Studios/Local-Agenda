//! Keys, mouse and language driven through the real frame.

use chrono::NaiveDate;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use super::{app_with, fixture, harness, shot};
use crate::app::{LocalApp, Page};
use crate::dialogs::Dialog;
use crate::range::View;

fn press(harness: &mut Harness<'_, LocalApp>, key: egui::Key) {
    for pressed in [true, false] {
        harness.input_mut().events.push(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE });
    }
    harness.run_steps(2);
}

fn click_at(harness: &mut Harness<'_, LocalApp>, pos: egui::Pos2, times: usize) {
    let button = egui::PointerButton::Primary;
    harness.input_mut().events.push(egui::Event::PointerMoved(pos));
    harness.run_steps(1);
    for _ in 0..times {
        for pressed in [true, false] {
            harness.input_mut().events.push(egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::NONE });
            harness.run_steps(1);
        }
    }
    harness.run_steps(2);
}

#[test]
fn the_keys_move_through_time_and_switch_views() {
    let dir = fixture("interact-keys");
    let mut app = app_with("interact-keys", &[&dir]);
    app.set_view(View::Week);
    let start = app.date;
    let mut harness = harness(app, 1100.0, 700.0);
    harness.run_steps(2);
    press(&mut harness, egui::Key::ArrowRight);
    assert_eq!(harness.state().date, start + chrono::Duration::days(7));
    press(&mut harness, egui::Key::ArrowLeft);
    press(&mut harness, egui::Key::ArrowLeft);
    assert_eq!(harness.state().date, start - chrono::Duration::days(7));
    press(&mut harness, egui::Key::T);
    assert_eq!(harness.state().date, start);
    for (key, view) in [(egui::Key::Num1, View::Agenda), (egui::Key::Num2, View::Day), (egui::Key::Num4, View::Month), (egui::Key::Num3, View::Week)]
    {
        press(&mut harness, key);
        assert_eq!(harness.state().view, view);
    }
    press(&mut harness, egui::Key::Num5);
    assert_eq!(harness.state().page, Page::Tasks);
    press(&mut harness, egui::Key::N);
    assert!(matches!(harness.state().dialog, Dialog::Task(_)), "N on the task list opens a new task");
    // With a dialog open the keys belong to it.
    press(&mut harness, egui::Key::Num1);
    assert_eq!(harness.state().page, Page::Tasks);
    harness.state_mut().dialog = Dialog::None;
    // The closed dialog's title field lets go of the keyboard on the next frame.
    harness.run_steps(2);
    press(&mut harness, egui::Key::Num1);
    press(&mut harness, egui::Key::N);
    assert!(matches!(harness.state().dialog, Dialog::Event(_)), "N on a calendar view opens a new event");
}

#[test]
fn closing_the_window_remembers_its_restored_size_and_maximized_state() {
    use crate::prefs::WindowSize;
    let dir = fixture("interact-window");
    let mut app = app_with("interact-window", &[&dir]);
    let rect = |w, h| Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h)));
    let info = |inner_rect, maximized, minimized| egui::ViewportInfo {
        inner_rect,
        maximized: Some(maximized),
        minimized: Some(minimized),
        ..Default::default()
    };
    app.track_window(&info(rect(1234.0, 777.0), false, false));
    assert_eq!(app.prefs.window, None, "nothing is written while the window is open");
    // Maximized: the screen-sized rect is not the size to come back to.
    app.track_window(&info(rect(1920.0, 1040.0), true, false));
    // Minimized: no size worth keeping either.
    app.track_window(&info(rect(0.0, 0.0), false, true));
    let mut closing = info(rect(1920.0, 1040.0), true, false);
    closing.events.push(egui::ViewportEvent::Close);
    app.track_window(&closing);
    assert_eq!(app.prefs.window, Some(WindowSize { width: 1234, height: 777, maximized: true }));
}

#[test]
fn a_double_click_on_a_month_day_makes_an_event_there() {
    let dir = fixture("interact-double");
    let mut app = app_with("interact-double", &[&dir]);
    app.set_view(View::Month);
    let mut harness = harness(app, 1100.0, 700.0);
    harness.run_steps(2);
    // Second row, third column of the grid: Wednesday 9 December 2026, with no events on it.
    click_at(&mut harness, egui::pos2(532.0, 268.0), 2);
    let Dialog::Event(form) = &harness.state().dialog else { panic!("no event dialog opened") };
    assert_eq!(form.start_date, NaiveDate::from_ymd_opt(2026, 12, 9).unwrap().format("%Y-%m-%d").to_string());
}

#[test]
fn the_window_follows_the_chosen_language() {
    let dir = fixture("interact-lang");
    let mut app = app_with("interact-lang", &[&dir]);
    app.prefs.language = "pt-br".into();
    app.set_view(View::Week);
    let mut harness = harness(app, 1100.0, 700.0);
    harness.run_steps(3);
    harness.get_by_label("Hoje");
    harness.get_by_label("Semana");
    shot(&mut harness, "week-pt-br");
    harness.state_mut().prefs.language = "en".into();
    harness.run_steps(2);
    harness.get_by_label("Today");
}

pub(super) fn drag(harness: &mut Harness<'_, LocalApp>, from: egui::Pos2, to: egui::Pos2) {
    let button = egui::PointerButton::Primary;
    let push = |harness: &mut Harness<'_, LocalApp>, event: egui::Event| harness.input_mut().events.push(event);
    push(harness, egui::Event::PointerMoved(from));
    harness.run_steps(1);
    push(harness, egui::Event::PointerButton { pos: from, button, pressed: true, modifiers: egui::Modifiers::NONE });
    harness.run_steps(1);
    for step in 1..=6 {
        let pos = from + (to - from) * (step as f32 / 6.0);
        push(harness, egui::Event::PointerMoved(pos));
        harness.run_steps(1);
    }
    push(harness, egui::Event::PointerButton { pos: to, button, pressed: false, modifiers: egui::Modifiers::NONE });
    harness.run_steps(3);
}

/// The day view on a day that is not today (so the grid starts at 07:00).
fn day_view(name: &str) -> Harness<'static, LocalApp> {
    let dir = fixture(name);
    let mut app = app_with(name, &[&dir]);
    app.today = NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
    app.date = NaiveDate::from_ymd_opt(2026, 12, 4).unwrap();
    app.set_view(View::Day);
    let mut harness = harness(app, 1100.0, 700.0);
    harness.run_steps(3);
    harness
}

#[test]
fn dragging_an_event_moves_it_and_its_bottom_edge_resizes_it() {
    let mut harness = day_view("interact-drag");
    // "Planning" is 10:00-11:00 on the 4th. Drag it one hour down.
    let (x, y10) = (700.0, y_at(&harness, 10.5));
    drag(&mut harness, egui::pos2(x, y10), egui::pos2(x, y10 + 48.0));
    harness.state_mut().store.settle();
    let times = |h: &Harness<'_, LocalApp>| {
        h.state().store.items(0).iter().find_map(|i| match i {
            localagenda_core::Item::Event(e) if e.title == "Planning" => {
                Some((e.start.in_zone(localagenda_core::Zone::UTC).time(), e.end.as_ref().map(|t| t.in_zone(localagenda_core::Zone::UTC).time())))
            }
            _ => None,
        })
    };
    let at = |h, m| chrono::NaiveTime::from_hms_opt(h, m, 0);
    assert_eq!(times(&harness), Some((at(11, 0).unwrap(), at(12, 0))), "moved one hour later");
    // Now it is 11:00-12:00: grab the bottom edge (3 px above 12:00) and pull it half an hour down.
    let edge = y_at(&harness, 12.0) - 4.0;
    drag(&mut harness, egui::pos2(x, edge), egui::pos2(x, edge + 24.0));
    harness.state_mut().store.settle();
    assert_eq!(times(&harness), Some((at(11, 0).unwrap(), at(12, 30))), "resized by half an hour");
}

#[test]
fn dragging_on_an_empty_slot_opens_a_new_event_of_that_length() {
    let mut harness = day_view("interact-create");
    let (from, to) = (y_at(&harness, 14.0) + 2.0, y_at(&harness, 16.0));
    drag(&mut harness, egui::pos2(700.0, from), egui::pos2(700.0, to));
    let Dialog::Event(form) = &harness.state().dialog else { panic!("no event dialog opened") };
    assert_eq!((form.start_time.as_str(), form.end_time.as_str()), ("14:00", "16:00"));
    assert_eq!(form.start_date, "2026-12-04");
}

/// The screen y of `hour` (a fraction) in the time grid of the last frame.
pub(super) fn y_at(harness: &Harness<'_, LocalApp>, hour: f32) -> f32 {
    let geo = harness.state().last_geo.as_ref().map_or((0.0, 48.0), |g| (g.top, g.hour_h));
    geo.0 + hour * geo.1
}

/// Presses Tab until the control named `name` has the keyboard; false when a whole round misses it.
fn tab_to(harness: &mut Harness<'_, LocalApp>, name: &str) -> bool {
    for _ in 0..300 {
        harness.key_press(egui::Key::Tab);
        harness.run_steps(1);
        if harness.query_by_label(name).is_some_and(|node| node.is_focused()) {
            return true;
        }
    }
    false
}

#[test]
fn events_in_the_week_and_month_views_take_tab_and_open_with_enter() {
    for (view, name) in [(View::Week, "Dentist, 14:30–15:30"), (View::Month, "Planning, 10:00–11:00")] {
        let dir = fixture("interact-event-focus");
        let mut app = app_with("interact-event-focus", &[&dir]);
        app.set_view(view);
        let mut harness = harness(app, 1100.0, 700.0);
        harness.run_steps(3);
        let node = harness.get_by_label(name);
        assert_eq!(format!("{:?}", node.accesskit_node().role()), "Button", "{view:?}: the event is a button for a screen reader");
        assert!(tab_to(&mut harness, name), "{view:?}: Tab never reaches {name:?}");
        shot(&mut harness, &format!("event-focus-{}", view.id()));
        harness.key_press(egui::Key::Enter);
        harness.run_steps(3);
        let Dialog::Event(form) = &harness.state().dialog else { panic!("{view:?}: Enter on the focused event opens nothing") };
        assert_eq!(form.title, name.split(',').next().unwrap_or_default(), "{view:?}");
    }
}

#[test]
fn a_focused_event_draws_the_focus_ring() {
    use crate::views::focus_ring_drawn;
    let dir = fixture("interact-event-ring");
    let mut app = app_with("interact-event-ring", &[&dir]);
    app.set_view(View::Week);
    let mut harness = harness(app, 1100.0, 700.0);
    harness.run_steps(3);
    assert!(tab_to(&mut harness, "Dentist, 14:30–15:30"));
    assert!(focus_ring_drawn(&harness.ctx), "the focused event has no ring");
}

#[test]
fn the_view_menu_shows_the_keys_that_switch_views() {
    let dir = fixture("interact-view-menu");
    let app = app_with("interact-view-menu", &[&dir]);
    let mut harness = harness(app, 1100.0, 700.0);
    harness.run_steps(2);
    harness.get_by_label("View").click();
    harness.run_steps(2);
    // A menu item's name carries its key, as egui reads the button's text.
    for name in ["Agenda 1", "Day 2", "Week 3", "Month 4", "Tasks 5", "Today T"] {
        assert!(harness.query_by_label(name).is_some(), "the View menu has no {name:?}");
    }
    harness.get_by_label("Week 3").click();
    harness.run_steps(2);
    assert_eq!(harness.state().view, View::Week);
}

/// Opens Edit and returns the Undo item's name and whether it is enabled.
fn edit_undo(harness: &mut Harness<'_, LocalApp>) -> (String, bool) {
    harness.get_by_label("Edit").click();
    harness.run_steps(2);
    let undo = harness.ctx.format_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Z));
    let name = format!("Undo {undo}");
    let enabled = !harness.get_by_label(&name).accesskit_node().is_disabled();
    (name, enabled)
}

#[test]
fn edit_undo_is_in_the_menu_with_its_key_and_only_when_there_is_something_to_undo() {
    use localagenda_core::{Item, Zone};
    let dir = fixture("interact-edit-undo");
    let app = app_with("interact-edit-undo", &[&dir]);
    let event = app.store.items(0).iter().find_map(|i| if let Item::Event(e) = i { Some(e.clone()) } else { None }).unwrap();
    let before = app.store.items(0).len();
    let mut harness = harness(app, 1100.0, 700.0);
    harness.run_steps(2);
    let (_, enabled) = edit_undo(&mut harness);
    assert!(!enabled, "nothing to undo yet");
    press(&mut harness, egui::Key::Escape);
    harness.state_mut().dialog = Dialog::Event(Box::new(crate::draft::EventForm::from_event(0, &event, Zone::UTC)));
    harness.run_steps(3);
    harness.get_by_label("Delete").click();
    harness.run_steps(3);
    harness.state_mut().store.settle();
    harness.run_steps(3);
    assert_eq!(harness.state().store.items(0).len(), before - 1);
    let (name, enabled) = edit_undo(&mut harness);
    assert!(enabled, "the delete can be undone");
    harness.get_by_label(&name).click();
    harness.run_steps(3);
    harness.state_mut().store.settle();
    assert_eq!(harness.state().store.items(0).len(), before, "Edit > Undo brought it back");
}
