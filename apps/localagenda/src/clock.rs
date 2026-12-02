//! The time zone and the date and time words the views show. Names come from the i18n catalogs
//! (English source strings), numbers from chrono.

use chrono::{Datelike, NaiveDate, NaiveDateTime, Timelike, Utc, Weekday};
use localagenda_core::Zone;

use crate::{i18n, tl};

/// The zone the window works in: `TZ` when it names one (what the CLI uses, so both agree), else
/// the system's, else UTC.
pub fn system_zone() -> Zone {
    if let Some(zone) = std::env::var("TZ").ok().and_then(|v| Zone::named(&v)) {
        return zone;
    }
    iana_time_zone::get_timezone().ok().and_then(|name| Zone::named(&name)).unwrap_or(Zone::UTC)
}

/// Today in `zone`.
pub fn today(zone: Zone) -> NaiveDate {
    Utc::now().with_timezone(&zone.0).date_naive()
}

/// The wall clock now in `zone`.
pub fn now(zone: Zone) -> NaiveDateTime {
    Utc::now().with_timezone(&zone.0).naive_local()
}

pub fn weekday_name(day: Weekday) -> &'static str {
    match day {
        Weekday::Mon => tl!("Monday"),
        Weekday::Tue => tl!("Tuesday"),
        Weekday::Wed => tl!("Wednesday"),
        Weekday::Thu => tl!("Thursday"),
        Weekday::Fri => tl!("Friday"),
        Weekday::Sat => tl!("Saturday"),
        Weekday::Sun => tl!("Sunday"),
    }
}

pub fn weekday_short(day: Weekday) -> &'static str {
    match day {
        Weekday::Mon => tl!("Mon"),
        Weekday::Tue => tl!("Tue"),
        Weekday::Wed => tl!("Wed"),
        Weekday::Thu => tl!("Thu"),
        Weekday::Fri => tl!("Fri"),
        Weekday::Sat => tl!("Sat"),
        Weekday::Sun => tl!("Sun"),
    }
}

pub fn month_name(month: u32) -> &'static str {
    match month {
        1 => tl!("January"),
        2 => tl!("February"),
        3 => tl!("March"),
        4 => tl!("April"),
        5 => tl!("May"),
        6 => tl!("June"),
        7 => tl!("July"),
        8 => tl!("August"),
        9 => tl!("September"),
        10 => tl!("October"),
        11 => tl!("November"),
        _ => tl!("December"),
    }
}

/// `09:30`.
pub fn time_text(t: NaiveDateTime) -> String {
    format!("{:02}:{:02}", t.hour(), t.minute())
}

/// `December 2026`.
pub fn month_title(date: NaiveDate) -> String {
    let year = date.year().to_string();
    i18n::tr_fmt("{month} {year}", &[("month", month_name(date.month())), ("year", year.as_str())])
}

/// `Wednesday, 2 December 2026`.
pub fn long_date(date: NaiveDate) -> String {
    let (day, year) = (date.day().to_string(), date.year().to_string());
    let args = [("weekday", weekday_name(date.weekday())), ("day", day.as_str()), ("month", month_name(date.month())), ("year", year.as_str())];
    i18n::tr_fmt("{weekday}, {day} {month} {year}", &args)
}

/// `Wed 2 Dec`.
pub fn short_date(date: NaiveDate) -> String {
    let (day, month): (String, String) = (date.day().to_string(), month_name(date.month()).chars().take(3).collect());
    i18n::tr_fmt("{weekday} {day} {month}", &[("weekday", weekday_short(date.weekday())), ("day", day.as_str()), ("month", month.as_str())])
}

/// The page title of the days `[from, to)`: one long date, or `Mon 30 Nov - Sun 6 Dec`.
pub fn range_title(from: NaiveDate, to: NaiveDate) -> String {
    let last = to - chrono::Duration::days(1);
    if from >= last {
        return long_date(from);
    }
    let (a, b) = (short_date(from), short_date(last));
    i18n::tr_fmt("{from} - {to}", &[("from", a.as_str()), ("to", b.as_str())])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_read_in_english_and_portuguese() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap();
        i18n::set_language("en");
        assert_eq!(long_date(d), "Wednesday, 2 December 2026");
        assert_eq!(month_title(d), "December 2026");
        assert_eq!(time_text(d.and_hms_opt(9, 5, 0).unwrap()), "09:05");
        i18n::set_language("pt-br");
        assert_eq!(month_title(d), "dezembro de 2026");
        assert_eq!(weekday_name(Weekday::Wed), "quarta-feira");
        i18n::set_language("en");
    }
}
