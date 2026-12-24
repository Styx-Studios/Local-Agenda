//! The agent's tray icon, through `craft-tray`: the notification area on Windows, a
//! StatusNotifierItem on Linux (pure Rust; KDE shows it, GNOME needs the AppIndicator extension,
//! and where the desktop has no tray the agent simply runs without an icon).
//!
//! The glyph is drawn for each size the tray uses (16, 20, 24, 32 px; source in the studio's
//! `tray-icons`), dark on a light bar and white on a dark one.

use std::sync::mpsc::Sender;

/// What the tray asks the agent to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrayCmd {
    /// Open the Local Agenda window (a click on the icon, or "Open").
    Open,
    /// Stop the reminders agent until the next sign-in.
    Quit,
}

/// The menu's words, in the language of the agent's start.
pub struct Labels {
    pub tooltip: String,
    pub open: String,
    pub quit: String,
}

const ART: craft_tray::Art = craft_tray::art!("../../icons/tray");

/// Puts the icon in the tray; its clicks and menu go to `to_agent`. `None`: the tray did not come
/// up. Dropping the tray removes the icon.
pub fn spawn(labels: Labels, to_agent: Sender<TrayCmd>) -> Option<craft_tray::Tray> {
    if cfg!(test) {
        return None;
    }
    craft_tray::spawn(
        craft_tray::Spec {
            id: "local-agenda",
            tooltip: labels.tooltip,
            art: ART,
            click: Some(TrayCmd::Open),
            // "Open" is in the menu too: some Linux tray hosts open the menu on every click.
            menu: vec![craft_tray::Item::new(labels.open, TrayCmd::Open), craft_tray::Item::new(labels.quit, TrayCmd::Quit)],
        },
        to_agent,
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_glyph_has_every_size_and_contrasts_with_the_bar() {
        assert_eq!(super::ART.check(), Ok(()));
    }
}
