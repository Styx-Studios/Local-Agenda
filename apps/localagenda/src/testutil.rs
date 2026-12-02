//! Helpers shared by the unit tests and the kittest suite.

use std::path::{Path, PathBuf};

/// An empty scratch folder, unique per test name and process.
pub fn tempdir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("localagenda-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// One `.ics` file with a single event (`start` and `end` as iCalendar local times, floating).
pub fn write_event(dir: &Path, uid: &str, title: &str, start: &str, end: &str) {
    let text = format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261201T000000Z\r\nDTSTART:{start}\r\nDTEND:{end}\r\nSUMMARY:{title}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    );
    std::fs::write(dir.join(format!("{uid}.ics")), text).unwrap();
}

/// One `.ics` file with a single task due on `due` (`YYYYMMDD`).
pub fn write_task(dir: &Path, uid: &str, title: &str, due: &str) {
    let text = format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//EN\r\nBEGIN:VTODO\r\nUID:{uid}\r\nDTSTAMP:20261201T000000Z\r\nDUE;VALUE=DATE:{due}\r\nSUMMARY:{title}\r\nEND:VTODO\r\nEND:VCALENDAR\r\n"
    );
    std::fs::write(dir.join(format!("{uid}.ics")), text).unwrap();
}
