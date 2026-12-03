//! Which reminders fire when: the same rules as the Android planner (`logic/Schedule.kt`), so a
//! calendar reminds the same way on both. Pure functions over the calendars' items; the agent and
//! the window feed them and hand the result to the system ([`super::notify`]).

use chrono::{DateTime, Duration, NaiveTime, Utc};
use localagenda_core::recur::expand;
use localagenda_core::{Item, When, Zone};

/// How far ahead reminders are planned (the agent re-plans long before this runs out).
pub const HORIZON: Duration = Duration::days(7);
/// At most this many reminders are handed to the system at once.
pub const CAP: usize = 200;
/// A task that has only a date falls due at this hour of the local day (as on Android).
pub const DATE_ONLY_DUE_HOUR: u32 = 9;

/// One reminder to show at `at`. It carries everything the notification says, so showing it never
/// opens a calendar folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alarm {
    /// Stable across re-plans: the calendar, the item, the occurrence and the instant.
    pub id: String,
    pub at: DateTime<Utc>,
    pub title: String,
    pub calendar_name: String,
    /// When the event is (or the task falls due).
    pub start: DateTime<Utc>,
    pub all_day: bool,
    /// Ring as an alarm (looping sound, stays on screen) instead of a plain reminder.
    pub ring: bool,
}

/// What the planner needs of one occurrence or task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub calendar: String,
    pub calendar_name: String,
    pub ring: bool,
    pub uid: String,
    pub title: String,
    pub start: DateTime<Utc>,
    pub all_day: bool,
    /// Minutes before `start` (negative: after).
    pub reminders: Vec<i32>,
}

/// The calendar a list of items comes from, as the planner names it.
#[derive(Debug, Clone, Copy)]
pub struct CalendarRef<'a> {
    /// A stable key (the folder path).
    pub key: &'a str,
    pub name: &'a str,
    pub ring: bool,
}

/// The reminder sources of one calendar from `from` on: each occurrence of an event that has
/// reminders, and each open task with a due time (at the due time when it has no reminders of its
/// own). A cancelled event and a done task give none.
pub fn sources(cal: CalendarRef<'_>, items: &[Item], from: DateTime<Utc>, to: DateTime<Utc>, zone: Zone) -> Vec<Source> {
    let source = |uid: &str, title: &str, start: DateTime<Utc>, all_day: bool, reminders: Vec<i32>| Source {
        calendar: cal.key.to_string(),
        calendar_name: cal.name.to_string(),
        ring: cal.ring,
        uid: uid.to_string(),
        title: title.to_string(),
        start,
        all_day,
        reminders,
    };
    // A reminder a week or two before reaches occurrences beyond the horizon.
    let reach = to + Duration::days(14);
    let mut out = Vec::new();
    for item in items {
        match item {
            Item::Event(e) => {
                if e.cancelled || e.reminders.is_empty() {
                    continue;
                }
                let minutes: Vec<i32> = e.reminders.iter().map(|r| r.minutes_before).collect();
                for o in expand(e, from, reach, zone).occurrences {
                    out.push(source(&o.uid, &o.title, o.start.instant(zone), o.all_day, minutes.clone()));
                }
            }
            Item::Task(t) => {
                let Some(due) = t.due.as_ref().filter(|_| !t.done) else { continue };
                let minutes = if t.reminders.is_empty() { vec![0] } else { t.reminders.iter().map(|r| r.minutes_before).collect() };
                out.push(source(&t.uid, &t.title, due_instant(due, zone), false, minutes));
            }
        }
    }
    out
}

/// The instant a task falls due: its time when it has one, [`DATE_ONLY_DUE_HOUR`] local when it
/// has only a date.
pub fn due_instant(due: &When, zone: Zone) -> DateTime<Utc> {
    match due {
        When::Date(d) => {
            let nine = NaiveTime::from_hms_opt(DATE_ONLY_DUE_HOUR, 0, 0).unwrap_or(NaiveTime::MIN);
            When::Floating(d.and_time(nine)).instant(zone)
        }
        other => other.instant(zone),
    }
}

/// The reminders that fall after `now` and within `horizon`, earliest first, at most `cap`. Two
/// reminders of one occurrence that land on the same instant count once.
pub fn plan(sources: &[Source], now: DateTime<Utc>, horizon: Duration, cap: usize) -> Vec<Alarm> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for s in sources {
        for &minutes in &s.reminders {
            let at = s.start - Duration::minutes(i64::from(minutes));
            if at <= now || at > now + horizon {
                continue;
            }
            let id = format!("{}|{}|{}|{}", s.calendar, s.uid, s.start.timestamp(), at.timestamp());
            if !seen.insert(id.clone()) {
                continue;
            }
            out.push(Alarm {
                id,
                at,
                title: s.title.clone(),
                calendar_name: s.calendar_name.clone(),
                start: s.start,
                all_day: s.all_day,
                ring: s.ring,
            });
        }
    }
    out.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())).then_with(|| a.id.cmp(&b.id)));
    out.truncate(cap);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use localagenda_core::{Event, Reminder, Task};

    fn when(s: &str) -> When {
        When::parse_input(s, Zone::UTC).unwrap()
    }

    fn utc(s: &str) -> DateTime<Utc> {
        when(s).instant(Zone::UTC)
    }

    fn cal(ring: bool) -> CalendarRef<'static> {
        CalendarRef { key: "/cal/work", name: "Work", ring }
    }

    fn event(uid: &str, start: &str, reminders: &[i32]) -> Item {
        let mut e = Event::new(uid, uid, when(start));
        e.reminders = reminders.iter().map(|&m| Reminder { minutes_before: m }).collect();
        Item::Event(e)
    }

    fn planned(items: &[Item], now: DateTime<Utc>, ring: bool) -> Vec<Alarm> {
        plan(&sources(cal(ring), items, now, now + HORIZON, Zone::UTC), now, HORIZON, CAP)
    }

    #[test]
    fn each_reminder_of_an_event_is_planned_before_its_start() {
        let now = utc("2026-12-03T08:00");
        let alarms = planned(&[event("standup", "2026-12-03T10:00", &[0, 15])], now, false);
        let at: Vec<_> = alarms.iter().map(|a| a.at).collect();
        assert_eq!(at, vec![utc("2026-12-03T09:45"), utc("2026-12-03T10:00")]);
        assert!(alarms.iter().all(|a| a.title == "standup" && a.calendar_name == "Work" && !a.ring));
    }

    #[test]
    fn a_ringing_calendar_makes_ringing_alarms() {
        let now = utc("2026-12-03T08:00");
        assert!(planned(&[event("a", "2026-12-03T10:00", &[0])], now, true)[0].ring);
    }

    #[test]
    fn past_far_cancelled_and_reminderless_events_give_nothing() {
        let now = utc("2026-12-03T08:00");
        let mut cancelled = Event::new("c", "c", when("2026-12-03T10:00"));
        cancelled.reminders = vec![Reminder { minutes_before: 0 }];
        cancelled.cancelled = true;
        let items = [
            event("past", "2026-12-03T07:00", &[0]),
            event("far", "2026-12-20T10:00", &[0]),
            event("none", "2026-12-03T10:00", &[]),
            Item::Event(cancelled),
        ];
        assert_eq!(planned(&items, now, false), vec![]);
    }

    #[test]
    fn a_recurring_event_reminds_at_each_occurrence_in_the_horizon() {
        let now = utc("2026-12-01T00:00");
        let mut e = Event::new("r", "every third day", when("2026-12-01T09:00"));
        e.recurrence = Some("FREQ=DAILY;INTERVAL=3".into());
        e.reminders = vec![Reminder { minutes_before: 10 }];
        let at: Vec<_> = planned(&[Item::Event(e)], now, false).iter().map(|a| a.at).collect();
        assert_eq!(at, vec![utc("2026-12-01T08:50"), utc("2026-12-04T08:50"), utc("2026-12-07T08:50")]);
    }

    #[test]
    fn a_task_reminds_at_its_due_time_and_a_date_only_one_at_nine() {
        let now = utc("2026-12-03T00:00");
        let mut timed = Task::new("t1", "pay rent");
        timed.due = Some(when("2026-12-04T18:30"));
        let mut dated = Task::new("t2", "call mom");
        dated.due = Some(when("2026-12-05"));
        let mut done = Task::new("t3", "done");
        done.due = Some(when("2026-12-04T10:00"));
        done.done = true;
        let got: Vec<_> =
            planned(&[Item::Task(timed), Item::Task(dated), Item::Task(done)], now, false).into_iter().map(|a| (a.title, a.at)).collect();
        assert_eq!(got, vec![("pay rent".to_string(), utc("2026-12-04T18:30")), ("call mom".to_string(), utc("2026-12-05T09:00"))]);
    }

    #[test]
    fn the_cap_keeps_the_earliest_and_duplicates_count_once() {
        let now = utc("2026-12-03T00:00");
        let items: Vec<Item> = (0..10).map(|h| event(&format!("e{h}"), &format!("2026-12-03T{:02}:00", h + 1), &[0, 0])).collect();
        let alarms = plan(&sources(cal(false), &items, now, now + HORIZON, Zone::UTC), now, HORIZON, 3);
        assert_eq!(alarms.iter().map(|a| a.title.as_str()).collect::<Vec<_>>(), vec!["e0", "e1", "e2"]);
    }

    #[test]
    fn a_re_plan_gives_the_same_ids() {
        let now = utc("2026-12-03T08:00");
        let later = now + Duration::minutes(1);
        let items = [event("a", "2026-12-03T10:00", &[5])];
        assert_eq!(planned(&items, now, false)[0].id, planned(&items, later, false)[0].id, "the system must not get the same reminder twice");
    }
}
