//! Dragging in the time grid: drag on an empty slot to make an event of that length, drag an event
//! to move it (to another time or day), drag its bottom edge to change its end. The geometry is
//! pure, so the rules are unit tests; the grid only reports where the pointer was.

use chrono::{Duration, NaiveDate};
use egui::Pos2;
use localagenda_core::Event;

use crate::entries::Entry;

/// Dragging snaps to this many minutes.
pub const SNAP: i64 = 15;

#[derive(Debug, Clone)]
pub enum Kind {
    /// An empty slot on this day.
    Create,
    Move(Box<Entry>),
    Resize(Box<Entry>),
}

#[derive(Debug, Clone)]
pub struct Drag {
    pub kind: Kind,
    pub from: Pos2,
}

/// Where the grid is on screen right now.
#[derive(Debug, Clone)]
pub struct Geo {
    /// Left edge of the first day column.
    pub left: f32,
    /// Top edge of 00:00.
    pub top: f32,
    pub col_w: f32,
    pub hour_h: f32,
    pub days: Vec<NaiveDate>,
}

/// Where a drag ends up: a day (index into [`Geo::days`]) and minutes from midnight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub day: usize,
    pub start: i64,
    pub end: i64,
}

impl Geo {
    fn column_of(&self, x: f32) -> usize {
        (((x - self.left) / self.col_w).floor().max(0.0) as usize).min(self.days.len().saturating_sub(1))
    }

    fn minutes_at(&self, y: f32) -> f32 {
        (y - self.top) / self.hour_h * 60.0
    }

    fn snapped(&self, y: f32) -> i64 {
        ((self.minutes_at(y) / SNAP as f32).round() as i64 * SNAP).clamp(0, 24 * 60)
    }

    /// How many minutes (days included) a move from `drag.from` to `to` shifts an event by.
    pub fn shift_of(&self, drag: &Drag, to: Pos2) -> i64 {
        let days = self.column_of(to.x) as i64 - self.column_of(drag.from.x) as i64;
        let dy = ((to.y - drag.from.y) / self.hour_h * 60.0 / SNAP as f32).round() as i64 * SNAP;
        days * 24 * 60 + dy
    }

    /// The result of dragging from `drag.from` to `to`.
    pub fn target(&self, drag: &Drag, to: Pos2) -> Target {
        match &drag.kind {
            Kind::Create => {
                let (a, b) = (self.snapped(drag.from.y), self.snapped(to.y));
                let (start, end) = (a.min(b), a.max(b));
                let start = start.min(24 * 60 - SNAP);
                Target { day: self.column_of(drag.from.x), start, end: end.max(start + SNAP) }
            }
            Kind::Move(entry) | Kind::Resize(entry) => {
                let (s, e) = entry.minutes_on(entry.start.date());
                let (s, e) = (i64::from(s), i64::from(e));
                let dy = ((to.y - drag.from.y) / self.hour_h * 60.0 / SNAP as f32).round() as i64 * SNAP;
                if matches!(drag.kind, Kind::Resize(_)) {
                    return Target { day: self.column_of(drag.from.x), start: s, end: (e + dy).max(s + SNAP) };
                }
                let moved = self.column_of(to.x) as i64 - self.column_of(drag.from.x) as i64;
                Target { day: (self.column_of(drag.from.x) as i64 + moved) as usize, start: s + dy, end: e + dy }
            }
        }
    }
}

/// `event` moved by `minutes` (negative: earlier).
pub fn shifted(event: &Event, minutes: i64) -> Event {
    let by = Duration::minutes(minutes);
    let mut moved = event.clone();
    moved.start = event.start.plus(by);
    moved.end = event.end.as_ref().map(|e| e.plus(by));
    moved
}

/// `event` ending `minutes` later (it keeps at least [`SNAP`] minutes).
pub fn resized(event: &Event, minutes: i64, zone: localagenda_core::Zone) -> Event {
    let mut changed = event.clone();
    let end = event.end.clone().unwrap_or_else(|| event.start.clone());
    let wanted = end.plus(Duration::minutes(minutes));
    let least = event.start.plus(Duration::minutes(SNAP));
    changed.end = Some(if wanted.instant(zone) < least.instant(zone) { least } else { wanted });
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use localagenda_core::{When, Zone};

    fn geo() -> Geo {
        let days = (0..7).map(|d| NaiveDate::from_ymd_opt(2026, 11, 30).unwrap() + Duration::days(d)).collect();
        Geo { left: 100.0, top: 0.0, col_w: 100.0, hour_h: 48.0, days }
    }

    fn entry(start: &str, end: &str) -> Box<Entry> {
        let at = |t: &str| When::parse_input(t, Zone::UTC).unwrap();
        let mut ev = Event::new("u", "t", at(start));
        ev.end = Some(at(end));
        let found = localagenda_core::query::events_between(
            &[localagenda_core::Item::Event(ev)],
            at("2026-11-29").instant(Zone::UTC),
            at("2026-12-20").instant(Zone::UTC),
            Zone::UTC,
        );
        Box::new(Entry::new(0, found.occurrences[0].clone(), Zone::UTC))
    }

    #[test]
    fn dragging_on_an_empty_slot_makes_a_snapped_range() {
        let drag = Drag { kind: Kind::Create, from: Pos2::new(250.0, 9.0 * 48.0 + 5.0) };
        let t = geo().target(&drag, Pos2::new(250.0, 10.5 * 48.0 + 2.0));
        assert_eq!(t, Target { day: 1, start: 9 * 60, end: 10 * 60 + 30 });
        // Dragging upwards works the same, and a tiny drag still gives a usable length.
        let up = geo().target(&drag, Pos2::new(250.0, 8.0 * 48.0));
        assert_eq!((up.start, up.end), (8 * 60, 9 * 60));
        let tiny = geo().target(&drag, Pos2::new(250.0, 9.0 * 48.0 + 6.0));
        assert_eq!(tiny.end - tiny.start, SNAP);
    }

    #[test]
    fn moving_goes_by_the_pointer_in_time_and_in_days() {
        let e = entry("2026-12-02T09:00", "2026-12-02T10:00");
        let drag = Drag { kind: Kind::Move(e), from: Pos2::new(350.0, 9.5 * 48.0) };
        let t = geo().target(&drag, Pos2::new(550.0, 9.5 * 48.0 + 48.0));
        assert_eq!((t.day, t.start, t.end), (4, 10 * 60, 11 * 60), "two columns right, one hour later");
    }

    #[test]
    fn resizing_moves_only_the_end_and_never_below_the_snap() {
        let e = entry("2026-12-02T09:00", "2026-12-02T10:00");
        let drag = Drag { kind: Kind::Resize(e), from: Pos2::new(350.0, 10.0 * 48.0) };
        let t = geo().target(&drag, Pos2::new(350.0, 11.0 * 48.0));
        assert_eq!((t.start, t.end), (9 * 60, 11 * 60));
        let shrink = geo().target(&drag, Pos2::new(350.0, 0.0));
        assert_eq!((shrink.start, shrink.end), (9 * 60, 9 * 60 + SNAP));
    }

    #[test]
    fn the_event_itself_is_shifted_or_resized() {
        let at = |t: &str| When::parse_input(t, Zone::UTC).unwrap();
        let mut ev = Event::new("u", "t", at("2026-12-02T09:00"));
        ev.end = Some(at("2026-12-02T10:00"));
        assert_eq!(shifted(&ev, 90).start, at("2026-12-02T10:30"));
        assert_eq!(shifted(&ev, -24 * 60).end, Some(at("2026-12-01T10:00")));
        assert_eq!(resized(&ev, 30, Zone::UTC).end, Some(at("2026-12-02T10:30")));
        assert_eq!(resized(&ev, -600, Zone::UTC).end, Some(at("2026-12-02T09:15")));
    }
}
