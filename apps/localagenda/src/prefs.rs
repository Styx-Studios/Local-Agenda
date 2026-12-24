//! What the app remembers between runs: the language, the calendar folders, the view, the window's
//! size. A small JSON
//! file in the config folder (`%APPDATA%\localagenda`, `$XDG_CONFIG_HOME/localagenda` or
//! `~/.config/localagenda`; `LOCALAGENDA_CONFIG_DIR` overrides it). The calendars themselves live in
//! their own folders; this file only lists where they are.
//!
//! Reading is tolerant: a missing or unreadable file gives the defaults and never stops the app.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::i18n;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// [`i18n::AUTO`] or a code from [`i18n::LANGUAGES`].
    pub language: String,
    /// `system` (follow the OS), `light` or `dark`: the ids of `craft_icons::ThemeMode`.
    pub theme: String,
    /// The calendar folders, in the order the side panel lists them.
    pub calendars: Vec<PathBuf>,
    /// The folder shown alone in the views; `None` is "All calendars".
    pub selected: Option<PathBuf>,
    /// A [`crate::range::View`] id.
    pub view: String,
    pub week_starts_sunday: bool,
    pub sidebar: bool,
    /// The window as it was closed last time (`None` before the first close).
    pub window: Option<WindowSize>,
    /// Calendar folders whose reminders ring as an alarm instead of a plain notification.
    pub ring: Vec<PathBuf>,
    /// The reminders agent runs in the background and starts with the system. The agent reads this
    /// too: switched off, it quits.
    pub background: bool,
}

/// The window's size in points and whether it was maximized. The position is not kept: a monitor
/// unplugged since would leave the window off screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowSize {
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

impl WindowSize {
    /// The first run's window: room for the week grid and the side panel on a laptop screen.
    pub const FIRST: WindowSize = WindowSize { width: 1280, height: 800, maximized: false };
    /// The smallest window the layout is drawn for (the viewport's minimum too).
    pub const MIN: [f32; 2] = [720.0, 440.0];
    /// Larger than any screen: a bigger stored size is a broken file.
    const MAX: u32 = 16_384;

    /// The size to open with, kept between the minimum and a sane maximum.
    pub fn inner_size(self) -> [f32; 2] {
        let clamp = |v: u32, min: f32| (v.min(Self::MAX) as f32).max(min);
        [clamp(self.width, Self::MIN[0]), clamp(self.height, Self::MIN[1])]
    }
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            language: i18n::AUTO.to_string(),
            theme: craft_icons::ThemeMode::System.id().to_string(),
            calendars: Vec::new(),
            selected: None,
            view: "agenda".into(),
            week_starts_sunday: false,
            sidebar: true,
            window: None,
            ring: Vec::new(),
            background: false,
        }
    }
}

impl Prefs {
    /// The theme mode; an unknown id is Automatic.
    pub fn mode(&self) -> craft_icons::ThemeMode {
        craft_icons::ThemeMode::from_id(&self.theme)
    }

    pub fn load_from(path: &Path) -> Prefs {
        let mut prefs: Prefs = std::fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        let known = prefs.language == i18n::AUTO || i18n::LANGUAGES.iter().any(|l| l.code == prefs.language);
        if !known {
            prefs.language = i18n::AUTO.to_string();
        }
        prefs
    }

    /// Replaces the file whole, flushed to the disk: a crash or the end of the session never leaves half a file. On
    /// Windows it insists for 0.7 s when something holds the file (an antivirus, a sync tool).
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        self.save_with(craft_atomic::RenameRetry::platform(), path)
    }

    /// Like [`Self::save_to`], with one try only.
    pub fn save_once_to(&self, path: &Path) -> std::io::Result<()> {
        self.save_with(craft_atomic::RenameRetry { attempts: 0, first_delay_ms: 0 }, path)
    }

    fn save_with(&self, retry: craft_atomic::RenameRetry, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        craft_atomic::atomic_write_custom(&craft_atomic::RealFs, retry, path, serde_json::to_string_pretty(self)?.as_bytes())
    }

    pub fn first_weekday(&self) -> chrono::Weekday {
        if self.week_starts_sunday { chrono::Weekday::Sun } else { chrono::Weekday::Mon }
    }
}

/// The preferences file.
pub fn prefs_path() -> PathBuf {
    config_dir().join("prefs.json")
}

/// The config folder: the preferences, the agent's lock and its record of shown reminders.
#[cfg(not(test))]
pub fn config_dir() -> PathBuf {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    env("LOCALAGENDA_CONFIG_DIR")
        .or_else(|| if cfg!(windows) { env("APPDATA").map(|d| d.join("localagenda")) } else { None })
        .or_else(|| env("XDG_CONFIG_HOME").map(|d| d.join("localagenda")))
        .or_else(|| env("HOME").map(|h| h.join(".config").join("localagenda")))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// A test's config folder is its own, whoever asks: never the person's.
#[cfg(test)]
pub fn config_dir() -> PathBuf {
    crate::testutil::root().join("config")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::tempdir;

    #[test]
    fn a_missing_or_broken_file_gives_the_defaults() {
        let dir = tempdir("prefs-missing");
        assert_eq!(Prefs::load_from(&dir.join("none.json")), Prefs::default());
        std::fs::write(dir.join("bad.json"), "{ not json").unwrap();
        assert_eq!(Prefs::load_from(&dir.join("bad.json")), Prefs::default());
    }

    #[test]
    fn prefs_round_trip_and_an_unknown_language_falls_back() {
        let dir = tempdir("prefs-roundtrip");
        let file = dir.join("p.json");
        let prefs = Prefs { calendars: vec![dir.join("work")], view: "week".into(), language: "pt-br".into(), ..Prefs::default() };
        prefs.save_to(&file).unwrap();
        assert_eq!(Prefs::load_from(&file), prefs);
        std::fs::write(&file, r#"{"language":"klingon","view":"month"}"#).unwrap();
        let loaded = Prefs::load_from(&file);
        assert_eq!((loaded.language.as_str(), loaded.view.as_str()), (i18n::AUTO, "month"));
    }

    #[test]
    fn the_window_size_round_trips_and_a_wild_one_is_kept_in_bounds() {
        let dir = tempdir("prefs-window");
        let file = dir.join("p.json");
        let window = WindowSize { width: 1500, height: 900, maximized: true };
        Prefs { window: Some(window), ..Prefs::default() }.save_to(&file).unwrap();
        assert_eq!(Prefs::load_from(&file).window, Some(window));
        assert_eq!(WindowSize { width: 10, height: 99_999_999, maximized: false }.inner_size(), [WindowSize::MIN[0], 16_384.0]);
        // A file from before the window was remembered still loads.
        std::fs::write(&file, r#"{"view":"week"}"#).unwrap();
        assert_eq!(Prefs::load_from(&file).window, None);
    }

    /// Each save puts a whole file in place of the old one (a second name of the old file still has the old text): one
    /// written in place is cut short by a crash or by the end of the session.
    #[test]
    fn the_file_is_replaced_whole() {
        let dir = tempdir("prefs-replaced");
        let (file, before) = (dir.join("prefs.json"), dir.join("before"));
        std::fs::write(&file, "old").unwrap();
        std::fs::hard_link(&file, &before).unwrap();
        Prefs { view: "week".into(), ..Prefs::default() }.save_to(&file).unwrap();
        assert_eq!(Prefs::load_from(&file).view, "week");
        assert_eq!(std::fs::read_to_string(&before).unwrap(), "old", "written in place");
    }

    #[test]
    fn a_save_that_fails_leaves_nothing_behind() {
        let dir = tempdir("prefs-refused");
        // A folder where the file goes.
        let file = dir.join("prefs.json");
        std::fs::create_dir(&file).unwrap();
        Prefs::default().save_to(&file).unwrap_err();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "the temporary file stayed");
    }
}
