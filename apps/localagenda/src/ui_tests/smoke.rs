//! A calendar folder is read and each view draws it.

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
