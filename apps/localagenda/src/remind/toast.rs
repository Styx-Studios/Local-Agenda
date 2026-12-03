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

#[cfg(test)]
mod tests {
    use super::*;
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
