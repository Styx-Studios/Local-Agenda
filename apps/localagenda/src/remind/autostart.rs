//! Starting the agent with the system: `HKCU\...\Run` on Windows, an XDG autostart entry on Linux.
//! Both point at this program with `--agent`; the AppImage's own path when run from one.

use std::path::PathBuf;

/// The name of the Run value and of the autostart file.
const NAME: &str = "Local Agenda reminders";
#[cfg(not(windows))]
const DESKTOP_FILE: &str = "com.localagenda.app-agent.desktop";

/// The program to start: the AppImage when this runs from one (its mount path changes each run).
pub fn program() -> Result<PathBuf, String> {
    if let Some(appimage) = std::env::var_os("APPIMAGE").filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(appimage));
    }
    std::env::current_exe().map_err(|e| e.to_string())
}

/// The command line the system runs at sign-in.
pub fn command_line(program: &std::path::Path) -> String {
    format!("\"{}\" --agent", program.display())
}

/// Turns starting with the system on or off.
pub fn set(on: bool) -> Result<(), String> {
    let program = program()?;
    imp::set(on, &program)
}

/// Starts the agent now (it exits at once when one already runs).
pub fn start_agent() -> Result<(), String> {
    let program = program()?;
    start_agent_from(&program)
}

/// Starts `program` as the agent.
pub fn start_agent_from(program: &std::path::Path) -> Result<(), String> {
    std::process::Command::new(program).arg("--agent").spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// What the window's "Run in the background" switch does to the system. Tests use `Record`: it
/// keeps what was asked and never touches the registry, the autostart folder or a process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Switch {
    System,
    Record { autostart: bool, starts: u32 },
}

impl Switch {
    /// Starting with the system on or off; on also starts the agent now.
    pub fn apply(&mut self, on: bool) -> Result<(), String> {
        match self {
            Switch::System => set(on).and_then(|()| if on { start_agent() } else { Ok(()) }),
            Switch::Record { autostart, starts } => {
                *autostart = on;
                if on {
                    *starts += 1;
                }
                Ok(())
            }
        }
    }
}

#[cfg(windows)]
mod imp {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};

    use super::{NAME, command_line};

    pub fn set(on: bool, program: &std::path::Path) -> Result<(), String> {
        let run = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Run", KEY_SET_VALUE)
            .map_err(|e| e.to_string())?;
        if on {
            run.set_value(NAME, &command_line(program)).map_err(|e| e.to_string())
        } else {
            match run.delete_value(NAME) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::PathBuf;

    use super::{DESKTOP_FILE, NAME, command_line};

    fn autostart_dir() -> Option<PathBuf> {
        let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        env("XDG_CONFIG_HOME").or_else(|| env("HOME").map(|h| h.join(".config"))).map(|d| d.join("autostart"))
    }

    pub fn set(on: bool, program: &std::path::Path) -> Result<(), String> {
        let dir = autostart_dir().ok_or("no HOME")?;
        let file = dir.join(DESKTOP_FILE);
        if on {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            std::fs::write(&file, super::desktop_entry(NAME, &command_line(program))).map_err(|e| e.to_string())
        } else {
            match std::fs::remove_file(&file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            }
        }
    }
}

/// The XDG autostart entry.
#[cfg_attr(windows, allow(dead_code))]
fn desktop_entry(name: &str, exec: &str) -> String {
    format!("[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\nIcon=com.localagenda.app\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_quotes_the_program_and_asks_for_the_agent() {
        let line = command_line(std::path::Path::new(r"C:\Program Files\Local Agenda\localagenda.exe"));
        assert_eq!(line, r#""C:\Program Files\Local Agenda\localagenda.exe" --agent"#);
    }

    #[test]
    fn the_autostart_entry_runs_the_agent_hidden() {
        let entry = desktop_entry(NAME, "\"/opt/la\" --agent");
        assert!(entry.contains("Exec=\"/opt/la\" --agent") && entry.contains("NoDisplay=true") && entry.starts_with("[Desktop Entry]"));
    }
}
