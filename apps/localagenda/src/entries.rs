//! What the views draw: the occurrences of the visible calendars in a range, with wall-clock
//! times in the user's zone so a view only compares plain dates and minutes.

use chrono::{Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use localagenda_core::query::events_between;
use localagenda_core::recur::Occurrence;
use localagenda_core::{Item, When, Zone};

/// Shortest height an event gets in a time grid: a point in time still needs a target.
const MIN_MINUTES: i32 = 30;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Index of the calendar in the app's list.
    pub cal: usize,
    pub occ: Occurrence,
    pub start: NaiveDateTime,
    /// Exclusive: for an all-day event, the midnight after its last day.
    pub end: NaiveDateTime,
}

impl Entry {
    pub fn new(cal: usize, occ: Occurrence, zone: Zone) -> Entry {
        let start = occ.start.in_zone(zone);
        let mut end = occ.end.in_zone(zone);
        if occ.all_day {
            if end <= start {
                end = start + Duration::days(1);
            }
        } else if end < start {
            end = start;
        }
        Entry { cal, occ, start, end }
    }

    pub fn all_day(&self) -> bool {
        self.occ.all_day
    }

    /// Whether the event shows on `day`: it starts then, or runs across it.
    pub fn on_day(&self, day: NaiveDate) -> bool {
        let next = day + Duration::days(1);
        let (from, to) = (day.and_time(NaiveTime::MIN), next.and_time(NaiveTime::MIN));
        self.start < to && (self.end > from || self.start.date() == day)
    }

    /// The part of `day` the event covers, in minutes from midnight, at least [`MIN_MINUTES`] tall.
    pub fn minutes_on(&self, day: NaiveDate) -> (i32, i32) {
        let minute = |t: NaiveDateTime| -> i32 {
            if t.date() < day {
                0
            } else if t.date() > day {
                24 * 60
            } else {
                (t.hour() * 60 + t.minute()) as i32
            }
        };
        let (start, end) = (minute(self.start), minute(self.end));
        let end = if end - start < MIN_MINUTES { (start + MIN_MINUTES).min(24 * 60) } else { end };
        (start.min(end - MIN_MINUTES).max(0), end)
    }
}

/// The occurrences on `[from, to)` of the events in each `(calendar index, items)` pair.
pub fn collect(sources: &[(usize, &[Item])], from: NaiveDate, to: NaiveDate, zone: Zone) -> Vec<Entry> {
    let instant = |d: NaiveDate| When::Date(d).instant(zone);
    let mut out = Vec::new();
    for (cal, items) in sources {
        let found = events_between(items, instant(from), instant(to), zone);
        out.extend(found.occurrences.into_iter().map(|o| Entry::new(*cal, o, zone)));
    }
    out.sort_by(|a, b| (!a.all_day(), a.start, &a.occ.title).cmp(&(!b.all_day(), b.start, &b.occ.title)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use localagenda_core::Event;

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, d).unwrap()
    }

    fn timed(title: &str, d: u32, from: &str, to: &str) -> Item {
        let at = |t: &str| When::parse_input(&format!("2026-12-{d:02}T{t}"), Zone::UTC);
        let mut e = Event::new(title, title, at(from).unwrap());
        e.end = at(to);
        Item::Event(e)
    }

    #[test]
    fn a_timed_event_covers_its_minutes() {
        let items = [timed("a", 2, "09:00", "10:30")];
        let all = collect(&[(0, &items)], day(1), day(8), Zone::UTC);
        assert_eq!(all.len(), 1);
        assert!(all[0].on_day(day(2)) && !all[0].on_day(day(3)) && !all[0].on_day(day(1)));
        assert_eq!(all[0].minutes_on(day(2)), (540, 630));
    }

    #[test]
    fn a_point_event_gets_a_minimum_height() {
        let mut e = Event::new("p", "p", When::parse_input("2026-12-02T23:50", Zone::UTC).unwrap());
        e.end = None;
        let all = collect(&[(0, &[Item::Event(e)])], day(1), day(8), Zone::UTC);
        let (s, t) = all[0].minutes_on(day(2));
        assert_eq!(t, 24 * 60);
        assert_eq!(t - s, MIN_MINUTES);
    }

    #[test]
    fn an_overnight_event_shows_on_both_days() {
        let items = [
            timed("n", 2, "22:00", "23:59"),
            Item::Event({
                let mut e = Event::new("o", "o", When::parse_input("2026-12-02T22:00", Zone::UTC).unwrap());
                e.end = When::parse_input("2026-12-03T02:00", Zone::UTC);
                e
            }),
        ];
        let all = collect(&[(0, &items)], day(1), day(8), Zone::UTC);
        let over = all.iter().find(|e| e.occ.title == "o").unwrap();
        assert!(over.on_day(day(2)) && over.on_day(day(3)) && !over.on_day(day(4)));
        assert_eq!(over.minutes_on(day(3)), (0, 120));
    }

    #[test]
    fn an_all_day_event_ends_the_day_after_its_last_day() {
        let mut e = Event::new("d", "d", When::Date(day(2)));
        e.end = Some(When::Date(day(4)));
        let all = collect(&[(0, &[Item::Event(e)])], day(1), day(8), Zone::UTC);
        let ev = &all[0];
        assert!(ev.on_day(day(2)) && ev.on_day(day(3)) && !ev.on_day(day(4)));
    }
}
