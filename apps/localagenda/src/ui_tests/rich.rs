//! A busy two-calendar fixture (overlaps, an all-day span, a weekly repeat, a crowded day) drawn in
//! every view, for the eye (`LOCALAGENDA_QA_RENDER=1`) and for the "+N more" rule.

use localagenda_core::{Calendar, Event, Item, When, Zone};

use super::{app_with, harness, shot};
use crate::range::View;
use crate::testutil::tempdir;

fn at(text: &str) -> When {
    When::parse_input(text, Zone::UTC).unwrap()
}

fn event(title: &str, start: &str, end: &str) -> Event {
    let mut e = Event::new(&localagenda_core::new_id(), title, at(start));
    e.end = Some(at(end));
    e
}

fn rich(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let (work, home) = (tempdir(&format!("{name}-work")), tempdir(&format!("{name}-home")));
    let w = Calendar::create(&work, "Work", Some("#4F46E5")).unwrap();
    let h = Calendar::create(&home, "Home", Some("#0B8F6B")).unwrap();
    let save = |c: &Calendar, e: Event| c.save(&Item::Event(e)).unwrap();
    save(&w, event("Planning", "2026-12-02T09:00", "2026-12-02T10:30"));
    save(&w, event("Design review", "2026-12-02T09:30", "2026-12-02T11:00"));
    save(&h, event("Dentist", "2026-12-02T10:00", "2026-12-02T10:45"));
    save(&w, event("Lunch with a very long title that cannot fit", "2026-12-02T12:00", "2026-12-02T13:00"));
    let mut trip = Event::new("trip", "Offsite", When::Date(chrono::NaiveDate::from_ymd_opt(2026, 12, 3).unwrap()));
    trip.end = Some(When::Date(chrono::NaiveDate::from_ymd_opt(2026, 12, 6).unwrap()));
    save(&w, trip);
    let mut weekly = event("Standup", "2026-11-30T09:00", "2026-11-30T09:15");
    weekly.recurrence = Some("FREQ=WEEKLY;BYDAY=MO,WE,FR".into());
    save(&h, weekly);
    for n in 0..6 {
        save(&h, event(&format!("Errand {n}"), "2026-12-09T14:00", "2026-12-09T15:00"));
    }
    (work, home)
}

#[test]
fn a_busy_calendar_draws_in_every_view() {
    let (work, home) = rich("rich");
    for view in View::ALL {
        let mut app = app_with("rich", &[&work, &home]);
        // A "today" outside the week: the grid starts at 07:00 instead of at the real clock.
        app.today = chrono::NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
        app.set_view(view);
        let mut harness = harness(app, 1100.0, 700.0);
        harness.run_steps(3);
        shot(&mut harness, &format!("rich-{}", view.id()));
    }
}

#[test]
fn a_repeat_expands_in_the_week_and_the_crowded_day_has_every_event() {
    let (work, home) = rich("rich-count");
    let mut app = app_with("rich-count", &[&work, &home]);
    app.set_view(View::Week);
    let standups = app.entries().iter().filter(|e| e.occ.title == "Standup").count();
    assert_eq!(standups, 3, "Monday, Wednesday and Friday");
    app.date = chrono::NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
    let errands = app.entries().iter().filter(|e| e.occ.title.starts_with("Errand")).count();
    assert_eq!(errands, 6);
    // Showing only the Work calendar hides the Home events.
    app.prefs.selected = Some(work.clone());
    assert!(app.entries().iter().all(|e| e.occ.title != "Standup" && !e.occ.title.starts_with("Errand")));
}
