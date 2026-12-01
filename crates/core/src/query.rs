//! Questions over loaded items: what happens in a range, which tasks are open, when am I free.

use chrono::{DateTime, Duration, NaiveDate, NaiveTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};

use crate::recur::{Expansion, Occurrence, expand};
use crate::{Item, Task, When, Zone};

/// Every occurrence of every event that touches `[from, to)`, in time order. Cancelled events
/// do not show. `truncated` is set when any event hit the expansion limit.
pub fn events_between(items: &[Item], from: DateTime<Utc>, to: DateTime<Utc>, zone: Zone) -> Expansion {
    let mut all = Expansion::default();
    for item in items {
        let Item::Event(ev) = item else { continue };
        if ev.cancelled {
            continue;
        }
        let one = expand(ev, from, to, zone);
        all.truncated |= one.truncated;
        if let Some(w) = one.warning {
            all.warning.get_or_insert(w);
        }
        all.occurrences.extend(one.occurrences);
    }
    all.occurrences.sort_by(|a, b| (a.start.instant(zone), &a.uid).cmp(&(b.start.instant(zone), &b.uid)));
    all
}

/// The tasks, open ones first (by due date, undated last), done ones after.
pub fn tasks(items: &[Item], include_done: bool, zone: Zone) -> Vec<Task> {
    let mut out: Vec<Task> = items
        .iter()
        .filter_map(|i| match i {
            Item::Task(t) if include_done || !t.done => Some(t.clone()),
            _ => None,
        })
        .collect();
    out.sort_by_key(|t| (t.done, t.due.as_ref().map(|d| d.instant(zone)).is_none(), t.due.as_ref().map(|d| d.instant(zone)), t.title.clone()));
    out
}

/// A stretch of free time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slot {
    pub start: When,
    pub end: When,
}

/// Free stretches of at least `min_minutes` on `day` between `from` and `to` (wall clock in
/// `zone`). Timed events block; all-day events do not.
pub fn free_slots(occurrences: &[Occurrence], day: NaiveDate, from: NaiveTime, to: NaiveTime, min_minutes: i64, zone: Zone) -> Vec<Slot> {
    let at = |t: NaiveTime| zone.0.from_local_datetime(&day.and_time(t)).earliest().map(|d| d.with_timezone(&Utc));
    let (Some(open), Some(close)) = (at(from), at(to)) else { return Vec::new() };
    let mut busy: Vec<(DateTime<Utc>, DateTime<Utc>)> = occurrences
        .iter()
        .filter(|o| !o.all_day)
        .map(|o| (o.start.instant(zone), o.end.instant(zone)))
        .filter(|(s, e)| *s < close && *e > open)
        .collect();
    busy.sort();
    let (mut slots, mut cursor) = (Vec::new(), open);
    let mut push = |s: DateTime<Utc>, e: DateTime<Utc>| {
        if e - s >= Duration::minutes(min_minutes.max(1)) {
            slots.push(Slot { start: When::from_instant(s, zone), end: When::from_instant(e, zone) });
        }
    };
    for (s, e) in busy {
        if s > cursor {
            push(cursor, s.min(close));
        }
        cursor = cursor.max(e);
    }
    if cursor < close {
        push(cursor, close);
    }
    slots
}
