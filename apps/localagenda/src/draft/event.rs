//! The event editor's form.

use chrono::{Duration, NaiveDateTime};
use localagenda_core::{Event, Reminder, When, Zone, new_id};

use super::{FormError, Repeat, parse_date, parse_datetime, when_for};

#[derive(Debug, Clone)]
pub struct EventForm {
    /// The event being edited (what the form does not show is kept from it); `None` for a new one.
    pub original: Option<Event>,
    /// Index of the calendar the event is in, or goes to.
    pub cal: usize,
    pub title: String,
    pub all_day: bool,
    pub start_date: String,
    pub start_time: String,
    /// For an all-day event this is the last day (the file stores the day after).
    pub end_date: String,
    pub end_time: String,
    pub location: String,
    pub notes: String,
    pub reminders: Vec<i32>,
    pub repeat: Repeat,
    pub error: Option<FormError>,
    /// Until the first frame: the title field takes the keyboard.
    pub fresh: bool,
}

fn date_text(t: NaiveDateTime) -> String {
    t.format("%Y-%m-%d").to_string()
}

fn time_text(t: NaiveDateTime) -> String {
    t.format("%H:%M").to_string()
}

impl EventForm {
    /// A new event starting at `start` (an hour long, or the one day when `all_day`).
    pub fn new(cal: usize, start: NaiveDateTime, all_day: bool) -> EventForm {
        let end = start + Duration::hours(1);
        EventForm {
            original: None,
            cal,
            title: String::new(),
            all_day,
            start_date: date_text(start),
            start_time: time_text(start),
            end_date: date_text(if all_day { start } else { end }),
            end_time: time_text(end),
            location: String::new(),
            notes: String::new(),
            reminders: Vec::new(),
            repeat: Repeat::Never,
            error: None,
            fresh: true,
        }
    }

    pub fn from_event(cal: usize, ev: &Event, zone: Zone) -> EventForm {
        let start = ev.start.in_zone(zone);
        let all_day = ev.start.is_date();
        let mut end = ev.end.as_ref().map_or(start, |e| e.in_zone(zone));
        if all_day {
            end = if end > start { end - Duration::days(1) } else { start };
        }
        EventForm {
            original: Some(ev.clone()),
            title: ev.title.clone(),
            location: ev.location.clone().unwrap_or_default(),
            notes: ev.notes.clone().unwrap_or_default(),
            reminders: ev.reminders.iter().map(|r| r.minutes_before).collect(),
            repeat: Repeat::from_rule(ev.recurrence.as_deref()),
            ..EventForm::new(cal, start, all_day).with_end(end)
        }
    }

    fn with_end(mut self, end: NaiveDateTime) -> EventForm {
        self.end_date = date_text(end);
        self.end_time = time_text(end);
        self
    }

    /// The event this form describes, or what is wrong with it.
    pub fn build(&self, zone: Zone) -> Result<Event, FormError> {
        let title = self.title.trim();
        if title.is_empty() {
            return Err(FormError::EmptyTitle);
        }
        let (start, end) = if self.all_day { self.all_day_span()? } else { self.timed_span(zone)? };
        let mut ev = self.original.clone().unwrap_or_else(|| Event::new(&new_id(), title, start.clone()));
        ev.title = title.to_string();
        ev.start = start;
        ev.end = Some(end);
        let text = |s: &str| Some(s.trim().to_string()).filter(|s| !s.is_empty());
        ev.location = text(&self.location);
        ev.notes = text(&self.notes);
        ev.recurrence = self.repeat.rule();
        ev.reminders = self.reminders.iter().map(|&minutes_before| Reminder { minutes_before }).collect();
        Ok(ev)
    }

    fn all_day_span(&self) -> Result<(When, When), FormError> {
        let start = parse_date(&self.start_date).ok_or(FormError::BadStart)?;
        let last = parse_date(&self.end_date).ok_or(FormError::BadEnd)?;
        if last < start {
            return Err(FormError::EndBeforeStart);
        }
        Ok((When::Date(start), When::Date(last + Duration::days(1))))
    }

    fn timed_span(&self, zone: Zone) -> Result<(When, When), FormError> {
        let start = parse_datetime(&self.start_date, &self.start_time).ok_or(FormError::BadStart)?;
        let end = parse_datetime(&self.end_date, &self.end_time).ok_or(FormError::BadEnd)?;
        if end < start {
            return Err(FormError::EndBeforeStart);
        }
        let original = self.original.as_ref();
        Ok((when_for(original.map(|e| &e.start), start, zone), when_for(original.and_then(|e| e.end.as_ref()), end, zone)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(h: u32, m: u32) -> NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 12, 2).unwrap().and_hms_opt(h, m, 0).unwrap()
    }

    #[test]
    fn a_new_form_defaults_to_an_hour() {
        let f = EventForm::new(0, at(9, 0), false);
        assert_eq!((f.start_time.as_str(), f.end_time.as_str(), f.end_date.as_str()), ("09:00", "10:00", "2026-12-02"));
        assert_eq!(f.build(Zone::UTC), Err(FormError::EmptyTitle));
    }

    #[test]
    fn a_timed_event_is_built_and_refused_when_wrong() {
        let mut f = EventForm::new(0, at(9, 0), false);
        f.title = "  Lunch ".into();
        f.location = " Cafe ".into();
        let ev = f.build(Zone::UTC).unwrap();
        assert_eq!((ev.title.as_str(), ev.location.as_deref()), ("Lunch", Some("Cafe")));
        assert_eq!(ev.start.in_zone(Zone::UTC), at(9, 0));
        f.end_time = "08:00".into();
        assert_eq!(f.build(Zone::UTC), Err(FormError::EndBeforeStart));
        f.end_time = "nine".into();
        assert_eq!(f.build(Zone::UTC), Err(FormError::BadEnd));
        f.start_date = "tomorrow".into();
        assert_eq!(f.build(Zone::UTC), Err(FormError::BadStart));
    }

    #[test]
    fn an_all_day_event_stores_the_day_after_its_last_day() {
        let mut f = EventForm::new(0, at(0, 0), true);
        f.title = "Trip".into();
        f.end_date = "2026-12-04".into();
        let ev = f.build(Zone::UTC).unwrap();
        assert_eq!(ev.end, Some(When::Date(chrono::NaiveDate::from_ymd_opt(2026, 12, 5).unwrap())));
        // Reading it back shows the same last day.
        assert_eq!(EventForm::from_event(0, &ev, Zone::UTC).end_date, "2026-12-04");
    }

    #[test]
    fn untouched_times_and_unknown_fields_are_kept() {
        let mut original = Event::new("u1", "Old", When::Floating(at(9, 0)));
        original.end = Some(When::Floating(at(10, 0)));
        original.exdates = vec![When::Floating(at(9, 0))];
        original.origin = Some("Hameko".into());
        let mut f = EventForm::from_event(0, &original, Zone::UTC);
        f.title = "New".into();
        f.repeat = Repeat::Weekly;
        let ev = f.build(Zone::UTC).unwrap();
        assert_eq!(ev.start, original.start, "the floating start is not rewritten as another kind");
        assert_eq!((ev.uid.as_str(), ev.origin.as_deref(), ev.exdates.len()), ("u1", Some("Hameko"), 1));
        assert_eq!(ev.recurrence.as_deref(), Some("FREQ=WEEKLY"));
    }
}
