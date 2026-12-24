//! UI tests without a window (egui_kittest): a calendar folder is loaded off the UI thread, every
//! view renders, dialogs fit the window. With `LOCALAGENDA_QA_RENDER=1` each test also saves a
//! PNG of what it drew under `target/qa/` (look at them after a visual change).

mod ai;
mod closing;
mod dialogs;
mod interact;
mod read_only;
mod reminders;
mod rich;
mod smoke;
mod status;
mod suite;
mod system;

use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use egui_kittest::Harness;
use localagenda_core::{Calendar, Zone};

use crate::app::LocalApp;
use crate::testutil::{tempdir, write_event, write_task};

/// The day every test pretends it is: a Wednesday.
pub fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 2).unwrap_or_default()
}

/// A calendar folder with a few events and tasks around [`today`].
pub fn fixture(name: &str) -> PathBuf {
    let dir = tempdir(name);
    Calendar::create(&dir, "Work", Some("#4F46E5")).unwrap();
    write_event(&dir, "standup", "Standup", "20261202T090000", "20261202T093000");
    write_event(&dir, "review", "Design review", "20261202T090000", "20261202T103000");
    write_event(&dir, "lunch", "Lunch with Ana", "20261202T120000", "20261202T133000");
    write_event(&dir, "dentist", "Dentist", "20261203T143000", "20261203T153000");
    write_event(&dir, "planning", "Planning", "20261204T100000", "20261204T110000");
    write_task(&dir, "report", "Send the report", "20261201");
    write_task(&dir, "gift", "Buy a gift", "20261202");
    dir
}

/// The app on a fresh preferences file listing `calendars`, already read.
pub fn app_with(name: &str, calendars: &[&Path]) -> LocalApp {
    let prefs_dir = tempdir(&format!("{name}-prefs"));
    let prefs = crate::prefs::Prefs { calendars: calendars.iter().map(|p| p.to_path_buf()).collect(), ..Default::default() };
    let file = prefs_dir.join("prefs.json");
    prefs.save_to(&file).unwrap();
    let mut app = LocalApp::with(&egui::Context::default(), craft_window::Frame::Desktop, Some(file), Zone::UTC);
    app.today = today();
    app.date = today();
    app.store.settle();
    app
}

/// A window of `width` x `height` that draws `app` like the real one (minus the update check).
pub fn harness(app: LocalApp, width: f32, height: f32) -> Harness<'static, LocalApp> {
    let harness = Harness::builder().with_size(egui::vec2(width, height)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut LocalApp| {
            crate::i18n::set_language(&app.prefs.language);
            app.store.poll();
            app.draw(ui);
        },
        app,
    );
    // The suite's icons are SVGs, loaded as at start.
    egui_extras::install_image_loaders(&harness.ctx);
    harness
}

/// Saves what the harness shows to `target/qa/<name>.png` when `LOCALAGENDA_QA_RENDER` is set.
pub fn shot(harness: &mut Harness<'_, LocalApp>, name: &str) {
    if std::env::var_os("LOCALAGENDA_QA_RENDER").is_none() {
        return;
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/qa");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    if let Ok(image) = harness.render() {
        let _ = image.save(dir.join(format!("{name}.png")));
    }
}
