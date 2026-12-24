//! Starting the agent with the system, through `craft-tray`: `HKCU\...\Run` on Windows, an XDG
//! autostart entry on Linux. Both point at this program with `--agent`; the AppImage's own path when
//! run from one.

use std::path::PathBuf;

use craft_tray::autostart::Entry;

/// The agent's entry. The names never change: they are how a later version finds (and removes) the
/// entry an earlier one wrote.
pub const ENTRY: Entry = Entry {
    run_value: "Local Agenda reminders",
    desktop_file: "com.localagenda.app-agent.desktop",
    name: "Local Agenda reminders",
    icon: "com.localagenda.app",
    args: &["--agent"],
};

/// The program to start: the AppImage when this runs from one (its mount path changes each run).
pub fn program() -> Result<PathBuf, String> {
    craft_tray::autostart::program().map_err(|e| e.to_string())
}

/// Turns starting with the system on or off.
pub fn set(on: bool) -> Result<(), String> {
    if cfg!(test) {
        return Err("not in tests".into());
    }
    ENTRY.set(on).map_err(|e| e.to_string())
}

/// Starts the agent now (it exits at once when one already runs).
pub fn start_agent() -> Result<(), String> {
    let program = program()?;
    start_agent_from(&program)
}

/// Starts `program` as the agent.
pub fn start_agent_from(program: &std::path::Path) -> Result<(), String> {
    if cfg!(test) {
        return Err("not in tests".into());
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// What the versions before `craft-tray` wrote, byte for byte: an update must replace its own entry,
    /// not add a second one.
    #[test]
    fn the_entry_is_the_one_earlier_versions_wrote() {
        let line = craft_tray::autostart::command_line(std::path::Path::new(r"C:\Program Files\Local Agenda\localagenda.exe"), ENTRY.args);
        assert_eq!(line, r#""C:\Program Files\Local Agenda\localagenda.exe" --agent"#);
        assert_eq!(ENTRY.run_value, "Local Agenda reminders");
        assert_eq!(ENTRY.desktop_file, "com.localagenda.app-agent.desktop");
        assert_eq!(
            craft_tray::autostart::xdg::desktop_entry(&ENTRY, std::path::Path::new("/opt/la")),
            "[Desktop Entry]\nType=Application\nName=Local Agenda reminders\nExec=\"/opt/la\" --agent\nIcon=com.localagenda.app\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n"
        );
    }
}
