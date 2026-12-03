//! Keeping the agent on the installed program. An update (the MSI, a package manager, the
//! AppImage updater) replaces the program file while the agent runs from the old one; nothing
//! stops that old agent, and it keeps the lock a new one would need. So:
//!
//! - the agent watches the file it started from and, once it has been replaced (and has stopped
//!   changing for a tick, so an installer still writing it is waited for), starts the new program
//!   with `--agent` and exits ([`Binary`]);
//! - the agent writes its version next to its lock, and the window, when it opens with the
//!   background on, asks an older agent to restart ([`at_start`], [`request_restart`]). An agent
//!   from before this (0.9 and older) writes no version and knows no request: the window stops it
//!   the one way it understands, the background preference switched off for a moment.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The running agent's version, next to its lock.
pub const VERSION_FILE: &str = "agent.version";
/// A request from the window: the agent restarts from its program on its next tick.
pub const RESTART_FILE: &str = "agent.restart";

/// What tells one build of the program on disk from another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stamp {
    len: u64,
    modified: Option<SystemTime>,
    /// The file itself (a package manager writes a new file rather than rewriting the old one).
    #[cfg(unix)]
    ino: u64,
}

impl Stamp {
    /// The stamp of `path` now; `None` while it cannot be read (an installer is replacing it).
    pub fn of(path: &Path) -> Option<Stamp> {
        let meta = std::fs::metadata(path).ok()?;
        Some(Stamp {
            len: meta.len(),
            modified: meta.modified().ok(),
            #[cfg(unix)]
            ino: std::os::unix::fs::MetadataExt::ino(&meta),
        })
    }
}

/// The program the agent started from, watched for a replacement.
pub struct Binary {
    path: PathBuf,
    start: Option<Stamp>,
    seen: Option<Stamp>,
}

impl Binary {
    pub fn new(path: PathBuf) -> Binary {
        let stamp = Stamp::of(&path);
        Binary { path, start: stamp, seen: stamp }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Whether the program was replaced: it reads differently from the start and the same as on
    /// the last call. Call once a tick.
    pub fn replaced(&mut self) -> bool {
        let now = Stamp::of(&self.path);
        self.check(now)
    }

    fn check(&mut self, now: Option<Stamp>) -> bool {
        let settled = now.is_some() && now == self.seen;
        self.seen = now;
        settled && self.start.is_some() && now != self.start
    }

    /// Takes the file as it is now as the one started from (a restart that could not start).
    pub fn accept(&mut self) {
        self.start = Stamp::of(&self.path);
        self.seen = self.start;
    }
}

/// Writes this agent's version into `dir`.
pub fn write_version(dir: &Path, version: &str) -> Result<(), String> {
    std::fs::write(dir.join(VERSION_FILE), version).map_err(|e| e.to_string())
}

/// The version the running agent wrote, if it wrote one.
pub fn agent_version(dir: &Path) -> Option<String> {
    std::fs::read_to_string(dir.join(VERSION_FILE)).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Asks the running agent to restart from its program.
pub fn request_restart(dir: &Path) -> Result<(), String> {
    std::fs::write(dir.join(RESTART_FILE), "").map_err(|e| e.to_string())
}

/// Whether a restart was asked; the request is used up.
pub fn take_request(dir: &Path) -> bool {
    std::fs::remove_file(dir.join(RESTART_FILE)).is_ok()
}

/// What the window does about the agent when it opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtStart {
    Nothing,
    /// No agent runs: start one.
    Start,
    /// An older agent runs: ask it to restart from the (updated) program.
    Restart,
    /// An agent from before the version file runs: stop it, then start one.
    StopOld,
}

/// The window's decision: `agent` is the running agent's version (`None`: it wrote none).
pub fn at_start(background: bool, running: bool, agent: Option<&str>, mine: &str) -> AtStart {
    if !background {
        return AtStart::Nothing;
    }
    if !running {
        return AtStart::Start;
    }
    match agent {
        None => AtStart::StopOld,
        Some(v) if older(v, mine) => AtStart::Restart,
        Some(_) => AtStart::Nothing,
    }
}

/// `a` is an older release than `b` (numbers of `X.Y.Z`; a pre-release counts as its release).
fn older(a: &str, b: &str) -> bool {
    let parse = |v: &str| -> Vec<u64> { v.split(['-', '+']).next().unwrap_or("").split('.').map(|n| n.parse().unwrap_or(0)).collect() };
    parse(a) < parse(b)
}

/// Switches the background preference in the file at `prefs_file` (the old agents' only stop).
pub fn set_background_in(prefs_file: &Path, on: bool) -> Result<(), String> {
    let mut prefs = crate::prefs::Prefs::load_from(prefs_file);
    prefs.background = on;
    prefs.save_to(prefs_file).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::tempdir;

    #[test]
    fn a_replaced_program_is_seen_once_it_stops_changing() {
        let dir = tempdir("restart-binary");
        let exe = dir.join("localagenda");
        std::fs::write(&exe, b"0.9.0").unwrap();
        let mut binary = Binary::new(exe.clone());
        assert!(!binary.replaced(), "the same program");
        std::fs::write(&exe, b"0.10.0 build").unwrap();
        assert!(!binary.replaced(), "just written: the installer may still be at it");
        assert!(binary.replaced(), "replaced and settled");
    }

    #[test]
    fn a_program_being_replaced_is_waited_for() {
        let start = Stamp {
            len: 1,
            modified: None,
            #[cfg(unix)]
            ino: 1,
        };
        let new = Stamp {
            len: 2,
            modified: None,
            #[cfg(unix)]
            ino: 2,
        };
        let mut binary = Binary { path: PathBuf::new(), start: Some(start), seen: Some(start) };
        assert!(!binary.check(None), "missing while the installer swaps it");
        assert!(!binary.check(None));
        assert!(!binary.check(Some(new)), "back, but not settled yet");
        assert!(binary.check(Some(new)));
        let mut unread = Binary { path: PathBuf::new(), start: None, seen: None };
        assert!(!unread.check(Some(new)) && !unread.check(Some(new)), "never read at start: nothing to compare");
    }

    #[test]
    fn a_restart_that_could_not_start_takes_the_new_program_as_its_own() {
        let dir = tempdir("restart-accept");
        let exe = dir.join("localagenda");
        std::fs::write(&exe, b"old").unwrap();
        let mut binary = Binary::new(exe.clone());
        std::fs::write(&exe, b"newer").unwrap();
        assert!(!binary.replaced());
        assert!(binary.replaced());
        binary.accept();
        assert!(!binary.replaced() && !binary.replaced());
    }

    #[test]
    fn the_version_file_and_the_request_go_through_the_config_folder() {
        let dir = tempdir("restart-files");
        assert_eq!(agent_version(&dir), None);
        write_version(&dir, "0.10.0").unwrap();
        assert_eq!(agent_version(&dir).as_deref(), Some("0.10.0"));
        assert!(!take_request(&dir));
        request_restart(&dir).unwrap();
        assert!(take_request(&dir));
        assert!(!take_request(&dir), "a request is used once");
    }

    #[test]
    fn the_window_restarts_only_an_older_agent() {
        assert_eq!(at_start(false, true, None, "0.10.0"), AtStart::Nothing);
        assert_eq!(at_start(true, false, None, "0.10.0"), AtStart::Start);
        assert_eq!(at_start(true, true, None, "0.10.0"), AtStart::StopOld, "0.9 writes no version");
        assert_eq!(at_start(true, true, Some("0.9.1"), "0.10.0"), AtStart::Restart);
        assert_eq!(at_start(true, true, Some("0.10.0"), "0.10.0"), AtStart::Nothing);
        assert_eq!(at_start(true, true, Some("0.11.0"), "0.10.0"), AtStart::Nothing, "a newer agent stays");
        assert_eq!(at_start(true, true, Some("0.10.0-rc.1"), "0.10.0"), AtStart::Nothing);
    }

    #[test]
    fn the_old_agents_stop_switches_only_the_background() {
        let dir = tempdir("restart-prefs");
        let file = dir.join("prefs.json");
        let prefs = crate::prefs::Prefs { background: true, language: "pt-br".into(), ..Default::default() };
        prefs.save_to(&file).unwrap();
        set_background_in(&file, false).unwrap();
        let read = crate::prefs::Prefs::load_from(&file);
        assert!(!read.background);
        assert_eq!(read.language, "pt-br");
        set_background_in(&file, true).unwrap();
        assert!(crate::prefs::Prefs::load_from(&file).background);
    }
}
