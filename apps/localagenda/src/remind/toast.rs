//! The Windows notification of a reminder, as toast XML. Snooze and Dismiss are the system's own
//! buttons (`activationType="system"`): Windows handles them with the app closed, so no COM
//! activator is needed. A ringing reminder uses the alarm scenario (looping alarm sound, stays on
//! screen until answered); a plain one the reminder scenario (stays until dismissed).

use super::plan::Alarm;

/// Minutes offered by the Snooze picker; the first one listed after the default is what a plain
/// click on Snooze uses.
const SNOOZE_MINUTES: [u32; 4] = [5, 10, 30, 60];
const SNOOZE_DEFAULT: u32 = 10;

/// The toast of `alarm`, with `title` and `body` already in the user's language.
pub fn xml(alarm: &Alarm, title: &str, body: &str, snooze_label: &str) -> String {
    let (scenario, audio) = if alarm.ring {
        ("alarm", r#"<audio src="ms-winsoundevent:Notification.Looping.Alarm" loop="true"/>"#)
    } else {
        ("reminder", r#"<audio src="ms-winsoundevent:Notification.Reminder"/>"#)
    };
    let choices: String = SNOOZE_MINUTES
        .iter()
        .map(|m| format!(r#"<selection id="{m}" content="{}"/>"#, escape(&snooze_label.replace("{minutes}", &m.to_string()))))
        .collect();
    format!(
        concat!(
            r#"<toast scenario="{scenario}">"#,
            r#"<visual><binding template="ToastGeneric"><text>{title}</text><text>{body}</text></binding></visual>"#,
            r#"<actions><input id="snooze" type="selection" defaultInput="{default}">{choices}</input>"#,
            r#"<action activationType="system" arguments="snooze" hint-inputId="snooze" content=""/>"#,
            r#"<action activationType="system" arguments="dismiss" content=""/></actions>"#,
            "{audio}</toast>"
        ),
        scenario = scenario,
        title = escape(title),
        body = escape(body),
        default = SNOOZE_DEFAULT,
        choices = choices,
        audio = audio,
    )
}

/// The toast's tag: unique per reminder and at most 64 characters (the system's limit), so the
/// reminder id (paths and uids) is hashed.
pub fn tag(alarm_id: &str) -> String {
    // FNV-1a: stable across runs and versions, unlike the std hasher.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in alarm_id.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

/// The group of the planned reminders in the system's schedule. The installed app uses [`PLAN_GROUP`].
/// A run with `LOCALAGENDA_CONFIG_DIR` set (a test build, a second profile) gets a group of its own,
/// derived from that folder: the toasts live under the app's one notification identity, which the
/// variable does not move, and a sync removes from its group whatever its plan lacks. Sharing the
/// group, a test run with an empty folder would delete the user's real reminders.
pub fn plan_group(config_dir_override: Option<&std::ffi::OsStr>) -> String {
    match config_dir_override.filter(|dir| !dir.is_empty()) {
        None => PLAN_GROUP.to_owned(),
        Some(dir) => format!("{PLAN_GROUP}-{:016x}", fnv1a(dir.as_encoded_bytes())),
    }
}

/// The planned reminders of the installed app.
pub const PLAN_GROUP: &str = "plan";

/// FNV-1a, 64 bits: the same group for the same folder in every version (std's hasher may change).
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &b| (hash ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_installed_app_keeps_the_plan_group() {
        assert_eq!(plan_group(None), "plan");
        assert_eq!(plan_group(Some(std::ffi::OsStr::new(""))), "plan", "empty counts as unset, as in the config folder");
    }

    #[test]
    fn a_run_with_its_own_config_folder_never_reaches_the_real_group() {
        let a = plan_group(Some(std::ffi::OsStr::new(r"C:\Temp\la-test")));
        let b = plan_group(Some(std::ffi::OsStr::new(r"C:\Temp\other")));
        assert_ne!(a, PLAN_GROUP);
        assert_ne!(a, b, "one group per folder");
        assert_eq!(a, plan_group(Some(std::ffi::OsStr::new(r"C:\Temp\la-test"))), "stable between runs");
        // Pinned: a new version must find the toasts an older one scheduled for the same folder.
        assert_eq!(plan_group(Some(std::ffi::OsStr::new("/tmp/la"))), format!("plan-{:016x}", fnv1a(b"/tmp/la")));
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert!(a.len() <= 64, "Windows limits a toast group to 64 characters");
    }
    use chrono::Utc;

    fn alarm(ring: bool) -> Alarm {
        Alarm { id: "a".into(), at: Utc::now(), title: "t".into(), calendar_name: "c".into(), start: Utc::now(), all_day: false, ring }
    }

    #[test]
    fn a_plain_reminder_and_a_ringing_one_use_their_scenarios_and_sounds() {
        let plain = xml(&alarm(false), "Dentist", "Today 10:00", "{minutes} min");
        assert!(plain.contains(r#"scenario="reminder""#) && plain.contains("Notification.Reminder") && !plain.contains("loop"));
        let ring = xml(&alarm(true), "Dentist", "Today 10:00", "{minutes} min");
        assert!(ring.contains(r#"scenario="alarm""#) && ring.contains("Looping.Alarm") && ring.contains(r#"loop="true""#));
    }

    #[test]
    fn snooze_and_dismiss_are_the_systems_buttons() {
        let x = xml(&alarm(false), "t", "b", "{minutes} minutes");
        assert!(x.contains(r#"activationType="system" arguments="snooze" hint-inputId="snooze""#));
        assert!(x.contains(r#"activationType="system" arguments="dismiss""#));
        assert!(x.contains(r#"<selection id="10" content="10 minutes"/>"#) && x.contains(r#"defaultInput="10""#));
    }

    #[test]
    fn text_is_escaped() {
        let x = xml(&alarm(false), "Tom & Jerry <3", "\"quoted\"", "{minutes}");
        assert!(x.contains("Tom &amp; Jerry &lt;3") && x.contains("&quot;quoted&quot;"));
    }

    #[test]
    fn the_tag_is_short_stable_and_distinct() {
        let long = format!("C:\\Users\\someone\\Sync\\{}|uid|1|2", "x".repeat(300));
        assert_eq!(tag(&long).len(), 16);
        assert_eq!(tag("a|b|1|2"), tag("a|b|1|2"));
        assert_ne!(tag("a|b|1|2"), tag("a|b|1|3"));
    }
}
