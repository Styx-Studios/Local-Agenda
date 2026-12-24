//! The line at the bottom: its buttons stay in the window whatever the texts say.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::{app_with, harness, shot};
use crate::app::{LocalApp, Undo};

/// A refusal as Windows says it, with a long path.
fn long_reason() -> String {
    let folder = r"C:\Users\Somebody With A Long Name\AppData\Roaming\localagenda\".repeat(3);
    format!("the preferences were not saved (cannot save {folder}prefs.json: Access is denied. (os error 5); the original file was not changed)")
}

fn window(name: &str, width: f32, toast: Option<&str>) -> Harness<'static, LocalApp> {
    let mut app = app_with(name, &[]);
    app.store.failure = Some(long_reason());
    if let Some(text) = toast {
        app.toast(text.into(), Some(Undo::Batch(Vec::new())));
    }
    let mut h = harness(app, width, 700.0);
    h.run_steps(4);
    h
}

fn inside(h: &Harness<'_, LocalApp>, button: &str, width: f32) {
    let rect = h.get_by_label(button).rect();
    assert!(rect.left() >= 0.0 && rect.right() <= width, "{button} at {rect:?} in a window of {width}");
}

#[test]
fn a_long_failure_is_dismissed_from_a_button_in_the_window() {
    for width in [1280.0, 720.0] {
        let mut h = window("status-long", width, None);
        inside(&h, "Dismiss", width);
        // Cut on the screen, whole for a screen reader.
        let whole = format!("Could not complete the change: {}", long_reason());
        let text = h.get_by_label(&whole).rect();
        assert!(text.right() <= h.get_by_label("Dismiss").rect().left(), "the text runs under the button");
        shot(&mut h, &format!("status-long-{width}"));
        h.get_by_label("Dismiss").click();
        h.run_steps(3);
        assert_eq!(h.state().store.failure, None, "{width}");
        assert!(h.query_by_label("Dismiss").is_none());
    }
}

#[test]
fn a_long_failure_leaves_room_for_the_undo_beside_it() {
    let long = "Moved to the trash: a title that goes on and on ".repeat(8);
    for (toast, width) in [("Moved to the trash: Dentist", 1280.0), ("Moved to the trash: Dentist", 720.0), (long.as_str(), 720.0)] {
        let mut h = window("status-both", width, Some(toast));
        for button in ["Dismiss", "Undo", "x"] {
            inside(&h, button, width);
        }
        h.get_by_label(toast);
        shot(&mut h, &format!("status-both-{width}-{}", toast.len()));
        h.get_by_label("Undo").click();
        h.get_by_label("x").click();
        h.run_steps(3);
        assert!(h.state().toast.is_none() && h.state().store.failure.is_some(), "only the toast goes");
    }
}
