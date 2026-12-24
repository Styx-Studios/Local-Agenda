//! Firing on the agent's own clock (Linux, where the system holds no schedule): which reminders are
//! due on a tick, without showing one twice, and the snooze.

use std::collections::BTreeMap;

use chrono::{DateTime, Duration, Utc};

use super::plan::Alarm;

/// A reminder missed while the computer slept or was off still shows if it is not older than this.
pub const MISSED_GRACE: Duration = Duration::minutes(60);
pub const SNOOZE: Duration = Duration::minutes(10);

/// The reminders already shown, by id, with their time: kept until they are older than the grace,
/// and saved so a restart of the agent does not show them again.
#[derive(Debug, Default, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Fired(BTreeMap<String, i64>);

impl Fired {
    pub fn load(path: &std::path::Path) -> Fired {
        std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        craft_atomic::atomic_write(path, serde_json::to_string(self)?.as_bytes())
    }

    pub fn contains(&self, id: &str) -> bool {
        self.0.contains_key(id)
    }

    pub fn insert(&mut self, alarm: &Alarm) {
        self.0.insert(alarm.id.clone(), alarm.at.timestamp());
    }

    /// Forgets what is too old to fire again anyway.
    pub fn prune(&mut self, now: DateTime<Utc>) {
        let oldest = (now - MISSED_GRACE - Duration::minutes(1)).timestamp();
        self.0.retain(|_, at| *at >= oldest);
    }
}

/// The reminders of `schedule` to show at `now`: due, not older than [`MISSED_GRACE`], not shown yet.
pub fn due<'a>(schedule: &'a [Alarm], fired: &Fired, now: DateTime<Utc>) -> Vec<&'a Alarm> {
    schedule.iter().filter(|a| a.at <= now && now - a.at <= MISSED_GRACE && !fired.contains(&a.id)).collect()
}

/// `alarm` again in [`SNOOZE`], as a reminder of its own.
pub fn snoozed(alarm: &Alarm, now: DateTime<Utc>) -> Alarm {
    let at = now + SNOOZE;
    Alarm { id: format!("snooze|{}|{}", alarm.id, at.timestamp()), at, ..alarm.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alarm(id: &str, at: DateTime<Utc>) -> Alarm {
        Alarm { id: id.into(), at, title: id.into(), calendar_name: String::new(), start: at, all_day: false, ring: false }
    }

    #[test]
    fn due_takes_what_is_due_and_recent_once() {
        let now = Utc::now();
        let schedule = vec![
            alarm("now", now),
            alarm("late", now - Duration::minutes(30)),
            alarm("stale", now - Duration::minutes(90)),
            alarm("later", now + Duration::minutes(1)),
        ];
        let mut fired = Fired::default();
        let ids: Vec<_> = due(&schedule, &fired, now).iter().map(|a| a.id.clone()).collect();
        assert_eq!(ids, vec!["now", "late"]);
        for a in due(&schedule, &Fired::default(), now) {
            fired.insert(a);
        }
        assert!(due(&schedule, &fired, now).is_empty(), "a shown reminder is not shown again");
    }

    #[test]
    fn the_fired_list_survives_a_restart_and_forgets_old_entries() {
        let dir = crate::testutil::tempdir("fired");
        let path = dir.join("fired.json");
        let now = Utc::now();
        let mut fired = Fired::default();
        fired.insert(&alarm("recent", now - Duration::minutes(5)));
        fired.insert(&alarm("old", now - Duration::hours(3)));
        fired.prune(now);
        fired.save(&path).unwrap();
        let back = Fired::load(&path);
        assert!(back.contains("recent") && !back.contains("old"));
    }

    #[test]
    fn a_snooze_is_a_new_reminder_ten_minutes_on() {
        let now = Utc::now();
        let s = snoozed(&alarm("a", now), now);
        assert_eq!(s.at, now + SNOOZE);
        assert_ne!(s.id, "a");
        assert_eq!(s.title, "a");
    }

    /// A list cut short reads as an empty one, and its reminders show twice: each save puts a whole file in place of
    /// the old one (a second name of the old file still has the old text).
    #[test]
    fn the_file_is_replaced_whole() {
        let dir = crate::testutil::tempdir("fired-replaced");
        let (path, before) = (dir.join("fired.json"), dir.join("before"));
        std::fs::write(&path, "old").unwrap();
        std::fs::hard_link(&path, &before).unwrap();
        let mut fired = Fired::default();
        fired.insert(&alarm("a", Utc::now()));
        fired.save(&path).unwrap();
        assert!(Fired::load(&path).contains("a"));
        assert_eq!(std::fs::read_to_string(&before).unwrap(), "old", "written in place");
    }

    #[test]
    fn a_save_that_fails_leaves_nothing_behind() {
        let dir = crate::testutil::tempdir("fired-refused");
        // A folder where the file goes.
        let path = dir.join("fired.json");
        std::fs::create_dir(&path).unwrap();
        Fired::default().save(&path).unwrap_err();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "the temporary file stayed");
    }
}
