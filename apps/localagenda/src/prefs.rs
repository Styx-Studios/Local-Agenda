//! What the app remembers between runs: the language, the calendar folders, the view. A small JSON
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
    /// The calendar folders, in the order the side panel lists them.
    pub calendars: Vec<PathBuf>,
    /// The folder shown alone in the views; `None` is "All calendars".
    pub selected: Option<PathBuf>,
    /// A [`crate::range::View`] id.
    pub view: String,
    pub week_starts_sunday: bool,
    pub sidebar: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            language: i18n::AUTO.to_string(),
            calendars: Vec::new(),
            selected: None,
            view: "agenda".into(),
            week_starts_sunday: false,
            sidebar: true,
        }
    }
}

impl Prefs {
    pub fn load_from(path: &Path) -> Prefs {
        let mut prefs: Prefs = std::fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        let known = prefs.language == i18n::AUTO || i18n::LANGUAGES.iter().any(|l| l.code == prefs.language);
        if !known {
            prefs.language = i18n::AUTO.to_string();
        }
        prefs
    }

    /// Writes through a temporary file so a crash never leaves half a file.
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(&tmp, path)
    }

    pub fn first_weekday(&self) -> chrono::Weekday {
        if self.week_starts_sunday { chrono::Weekday::Sun } else { chrono::Weekday::Mon }
    }
}

/// The preferences file.
pub fn prefs_path() -> PathBuf {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let dir = env("LOCALAGENDA_CONFIG_DIR")
        .or_else(|| if cfg!(windows) { env("APPDATA").map(|d| d.join("localagenda")) } else { None })
        .or_else(|| env("XDG_CONFIG_HOME").map(|d| d.join("localagenda")))
        .or_else(|| env("HOME").map(|h| h.join(".config").join("localagenda")))
        .unwrap_or_else(|| PathBuf::from("."));
    dir.join("prefs.json")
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
}
