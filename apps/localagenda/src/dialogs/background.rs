//! "Run in the background and start with the system": one switch, drawn by File > Reminders and
//! by Settings, so the two can never disagree.

use crate::app::LocalApp;
use crate::{i18n, tl};

/// The switch, its hint, and what the system says about the agent.
pub fn switch(app: &mut LocalApp, ui: &mut egui::Ui) {
    let mut background = app.prefs.background;
    if ui.checkbox(&mut background, tl!("Run in the background and start with the system")).changed() {
        set(app, background);
    }
    let hint = if cfg!(windows) {
        tl!(
            "Windows shows the reminders even with Local Agenda closed. In the background, the tray icon also picks up changes made while the window is closed (a sync app)."
        )
    } else {
        tl!("On Linux the reminders are shown by the background agent: leave this on to get them.")
    };
    ui.label(egui::RichText::new(hint).small().weak());
    if app.prefs.background && app.reminder_status.agent_running == Some(false) {
        ui.label(egui::RichText::new(tl!("The background agent is not running. Switch it off and on to start it.")).small());
    }
}

/// Saves the preference, then starts (or stops) the agent with the system.
fn set(app: &mut LocalApp, on: bool) {
    app.prefs.background = on;
    // The agent reads this setting when it starts (and quits when it is off): save it first.
    app.save_prefs();
    match app.background.apply(on) {
        Ok(()) => app.reminder_status.agent_running = None,
        Err(e) => app.toast(i18n::tr_fmt("Could not change the background setting: {error}", &[("error", e.as_str())]), None),
    }
}
