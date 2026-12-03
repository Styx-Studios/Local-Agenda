//! What a reminder says: the title, and when and where in a second line ("10:00 · Work").
//!
//! The text is written when the reminder is handed to the system, possibly days before it shows,
//! so it never says "today" or "tomorrow": the time alone when the event is on the day the reminder
//! shows, the date as well when it is on another day.

use localagenda_core::Zone;

use super::plan::Alarm;
use crate::{clock, i18n, tl};

/// The title line; an untitled item still says something.
pub fn title(alarm: &Alarm) -> String {
    if alarm.title.trim().is_empty() { tl!("(no title)").to_string() } else { alarm.title.clone() }
}

/// "10:00 · Work", "All day · Home", "Fri 4 Dec 18:30 · Work", "Fri 4 Dec, all day".
pub fn body(alarm: &Alarm, zone: Zone) -> String {
    let start = alarm.start.with_timezone(&zone.0).naive_local();
    let same_day = start.date() == alarm.at.with_timezone(&zone.0).date_naive();
    let when = match (alarm.all_day, same_day) {
        (true, true) => tl!("All day").to_string(),
        (true, false) => i18n::tr_fmt("{day}, all day", &[("day", clock::short_date(start.date()).as_str())]),
        (false, true) => clock::time_text(start),
        (false, false) => format!("{} {}", clock::short_date(start.date()), clock::time_text(start)),
    };
    if alarm.calendar_name.trim().is_empty() { when } else { format!("{when} · {}", alarm.calendar_name) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;
    use localagenda_core::When;

    fn alarm(start: &str, before_minutes: i64, all_day: bool, cal: &str) -> Alarm {
        let start = When::parse_input(start, Zone::UTC).map(|w| w.instant(Zone::UTC)).unwrap();
        Alarm {
            id: "x".into(),
            at: start - Duration::minutes(before_minutes),
            title: String::new(),
            calendar_name: cal.into(),
            start,
            all_day,
            ring: false,
        }
    }

    #[test]
    fn the_second_line_says_the_time_and_the_date_only_when_it_is_another_day() {
        crate::i18n::set_language("en");
        assert_eq!(body(&alarm("2026-12-03T10:00", 15, false, "Work"), Zone::UTC), "10:00 · Work");
        assert_eq!(body(&alarm("2026-12-07T18:30", 24 * 60, false, ""), Zone::UTC), "Mon 7 Dec 18:30");
        assert_eq!(body(&alarm("2026-12-04", 0, true, "Home"), Zone::UTC), "All day · Home");
        assert_eq!(body(&alarm("2026-12-04", 60, true, "Home"), Zone::UTC), "Fri 4 Dec, all day · Home");
    }

    #[test]
    fn an_untitled_item_still_has_a_title() {
        crate::i18n::set_language("en");
        assert_eq!(title(&alarm("2026-12-07T18:30", 0, false, "")), "(no title)");
    }
}
