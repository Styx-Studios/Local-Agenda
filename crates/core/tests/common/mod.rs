#![allow(dead_code)]

use std::path::Path;

use localagenda_core::Calendar;

/// A calendar in a temporary folder (never a user's folder).
pub fn calendar(dir: &Path) -> Calendar {
    Calendar::create(dir, "Test", None).expect("create the calendar")
}

pub fn ics(body: &str) -> String {
    format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other App//EN\r\n{body}END:VCALENDAR\r\n")
}

pub fn event_ics(uid: &str, extra: &str) -> String {
    ics(&format!(
        "BEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261201T100000Z\r\nDTSTART:20261203T140000Z\r\nDTEND:20261203T150000Z\r\nSUMMARY:Meeting {uid}\r\n{extra}END:VEVENT\r\n"
    ))
}

pub fn write(dir: &Path, name: &str, text: &str) {
    std::fs::write(dir.join(name), text).expect("write a fixture");
}

pub fn read(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).expect("read a file")
}
