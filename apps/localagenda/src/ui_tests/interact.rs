//! Keys, mouse and language driven through the real frame.

use chrono::NaiveDate;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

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
    assert!(matches!(harness.state().dialog, Dialog::Event(_)), "N opens a new event");
    // With a dialog open the keys belong to it.
    press(&mut harness, egui::Key::Num1);
    assert_eq!(harness.state().page, Page::Tasks);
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
