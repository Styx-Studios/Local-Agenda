//! Pure rule of the Tasks view: which group a task belongs to on a given day. No UI here.

use chrono::NaiveDate;
use localagenda_core::{Task, Zone};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // used by the Tasks view (next step)
pub enum Group {
    Overdue,
    Today,
    Upcoming,
    NoDate,
    Done,
}

#[allow(dead_code)]
impl Group {
    /// The order the view lists them in.
    pub const ORDER: [Group; 5] = [Group::Overdue, Group::Today, Group::Upcoming, Group::NoDate, Group::Done];
}

/// The group a task belongs to on `today`. A due time earlier today is still "Today": a task is
/// overdue from the next day on.
#[allow(dead_code)]
pub fn group_of(task: &Task, today: NaiveDate, zone: Zone) -> Group {
    if task.done {
        return Group::Done;
    }
    match task.due.as_ref().map(|d| d.in_zone(zone).date()) {
        None => Group::NoDate,
        Some(day) if day < today => Group::Overdue,
        Some(day) if day == today => Group::Today,
        Some(_) => Group::Upcoming,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use localagenda_core::When;

    #[test]
    fn tasks_fall_in_their_group() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap();
        let make = |due: Option<(u32, u32)>, done: bool| {
            let mut t = Task::new("u", "t");
            t.due = due.map(|(m, d)| When::Date(NaiveDate::from_ymd_opt(2026, m, d).unwrap()));
            t.done = done;
            t
        };
        let g = |t: &Task| group_of(t, today, Zone::UTC);
        assert_eq!(g(&make(Some((12, 1)), false)), Group::Overdue);
        assert_eq!(g(&make(Some((12, 2)), false)), Group::Today);
        assert_eq!(g(&make(Some((12, 9)), false)), Group::Upcoming);
        assert_eq!(g(&make(None, false)), Group::NoDate);
        assert_eq!(g(&make(Some((12, 1)), true)), Group::Done);
    }
}
