//! Pure date arithmetic of the calendar views: which days a view covers, the month grid and how
//! "previous" and "next" move. No UI here, so every rule is a unit test.

use chrono::{Datelike, Duration, Months, NaiveDate, Weekday};

/// How many days the agenda list looks ahead.
pub const AGENDA_DAYS: i64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Agenda,
    Day,
    Week,
    Month,
}

impl View {
    pub const ALL: [View; 4] = [View::Agenda, View::Day, View::Week, View::Month];

    /// The stable id kept in the preferences file.
    pub fn id(self) -> &'static str {
        match self {
            View::Agenda => "agenda",
            View::Day => "day",
            View::Week => "week",
            View::Month => "month",
        }
    }

    pub fn from_id(id: &str) -> View {
        View::ALL.into_iter().find(|v| v.id() == id).unwrap_or_default()
    }
}

/// The first day of the week that contains `date`.
pub fn week_start(date: NaiveDate, first: Weekday) -> NaiveDate {
    let back = (7 + date.weekday().num_days_from_monday() as i64 - first.num_days_from_monday() as i64) % 7;
    date - Duration::days(back)
}

/// The weeks of the month grid of `date`: whole weeks from the one holding the 1st to the one
/// holding the last day (four to six rows).
pub fn month_grid(date: NaiveDate, first: Weekday) -> Vec<[NaiveDate; 7]> {
    let first_of_month = date.with_day(1).unwrap_or(date);
    let last_of_month = first_of_month.checked_add_months(Months::new(1)).map_or(first_of_month, |d| d - Duration::days(1));
    let mut cursor = week_start(first_of_month, first);
    let mut rows = Vec::new();
    while cursor <= last_of_month {
        rows.push(std::array::from_fn(|i| cursor + Duration::days(i as i64)));
        cursor += Duration::days(7);
    }
    rows
}

/// The days `[from, to)` a view shows when it is on `date`.
pub fn range_for(view: View, date: NaiveDate, first: Weekday) -> (NaiveDate, NaiveDate) {
    match view {
        View::Agenda => (date, date + Duration::days(AGENDA_DAYS)),
        View::Day => (date, date + Duration::days(1)),
        View::Week => {
            let start = week_start(date, first);
            (start, start + Duration::days(7))
        }
        View::Month => {
            let grid = month_grid(date, first);
            let start = grid.first().map_or(date, |w| w[0]);
            (start, start + Duration::days(7 * grid.len() as i64))
        }
    }
}

/// `date` moved `steps` pages of `view` (negative: back).
pub fn shift(view: View, date: NaiveDate, steps: i32) -> NaiveDate {
    let days = |n: i64| date + Duration::days(n * i64::from(steps));
    match view {
        View::Agenda | View::Week => days(7),
        View::Day => days(1),
        View::Month => {
            let months = Months::new(steps.unsigned_abs());
            let moved = if steps >= 0 { date.checked_add_months(months) } else { date.checked_sub_months(months) };
            moved.unwrap_or(date)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn the_week_starts_on_the_chosen_day() {
        // 2026-12-02 is a Wednesday.
        assert_eq!(week_start(d(2026, 12, 2), Weekday::Mon), d(2026, 11, 30));
        assert_eq!(week_start(d(2026, 12, 2), Weekday::Sun), d(2026, 11, 29));
        assert_eq!(week_start(d(2026, 11, 30), Weekday::Mon), d(2026, 11, 30));
    }

    #[test]
    fn the_month_grid_covers_whole_weeks() {
        let grid = month_grid(d(2026, 12, 2), Weekday::Mon);
        assert_eq!(grid.len(), 5);
        assert_eq!(grid[0][0], d(2026, 11, 30));
        assert_eq!(grid[4][6], d(2027, 1, 3));
        // February 2027 starts on a Monday and has 28 days: exactly four rows.
        assert_eq!(month_grid(d(2027, 2, 10), Weekday::Mon).len(), 4);
        // A month that straddles six weeks.
        assert_eq!(month_grid(d(2026, 8, 1), Weekday::Mon).len(), 6);
    }

    #[test]
    fn each_view_has_its_range() {
        let day = d(2026, 12, 2);
        assert_eq!(range_for(View::Day, day, Weekday::Mon), (day, d(2026, 12, 3)));
        assert_eq!(range_for(View::Week, day, Weekday::Mon), (d(2026, 11, 30), d(2026, 12, 7)));
        assert_eq!(range_for(View::Month, day, Weekday::Mon), (d(2026, 11, 30), d(2027, 1, 4)));
        assert_eq!(range_for(View::Agenda, day, Weekday::Mon), (day, d(2027, 1, 31)));
    }

    #[test]
    fn previous_and_next_move_one_page() {
        let day = d(2026, 1, 31);
        assert_eq!(shift(View::Day, day, 1), d(2026, 2, 1));
        assert_eq!(shift(View::Week, day, -1), d(2026, 1, 24));
        // The month clamps to its last day instead of overflowing.
        assert_eq!(shift(View::Month, day, 1), d(2026, 2, 28));
        assert_eq!(shift(View::Month, d(2026, 3, 31), -1), d(2026, 2, 28));
    }

    #[test]
    fn view_ids_round_trip_and_unknown_falls_back() {
        for v in View::ALL {
            assert_eq!(View::from_id(v.id()), v);
        }
        assert_eq!(View::from_id("nonsense"), View::Agenda);
    }
}
