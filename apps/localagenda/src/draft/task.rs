//! The task editor's form.

use chrono::NaiveDate;
use localagenda_core::{Task, When, Zone, new_id};

use super::{FormError, parse_date};

#[derive(Debug, Clone)]
pub struct TaskForm {
    pub original: Option<Task>,
    pub cal: usize,
    pub title: String,
    pub notes: String,
    pub has_due: bool,
    pub due_date: String,
    pub done: bool,
    pub error: Option<FormError>,
    /// Until the first frame: the title field takes the keyboard.
    pub fresh: bool,
}

impl TaskForm {
    pub fn new(cal: usize, due: Option<NaiveDate>) -> TaskForm {
        TaskForm {
            original: None,
            cal,
            title: String::new(),
            notes: String::new(),
            has_due: due.is_some(),
            due_date: due.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default(),
            done: false,
            error: None,
            fresh: true,
        }
    }

    pub fn from_task(cal: usize, task: &Task, zone: Zone) -> TaskForm {
        let due = task.due.as_ref().map(|d| d.in_zone(zone).date());
        TaskForm {
            original: Some(task.clone()),
            title: task.title.clone(),
            notes: task.notes.clone().unwrap_or_default(),
            done: task.done,
            ..TaskForm::new(cal, due)
        }
    }

    pub fn build(&self, zone: Zone) -> Result<Task, FormError> {
        let title = self.title.trim();
        if title.is_empty() {
            return Err(FormError::EmptyTitle);
        }
        let due = if self.has_due { Some(parse_date(&self.due_date).ok_or(FormError::BadDue)?) } else { None };
        let mut task = self.original.clone().unwrap_or_else(|| Task::new(&new_id(), title));
        task.title = title.to_string();
        task.notes = Some(self.notes.trim().to_string()).filter(|n| !n.is_empty());
        // A due time that already falls on the chosen day is kept as it was.
        let unchanged = task.due.as_ref().is_some_and(|d| Some(d.in_zone(zone).date()) == due);
        if !unchanged {
            task.due = due.map(When::Date);
        }
        if self.done != task.done {
            task.completed_at = if self.done { Some(When::now()) } else { None };
        }
        task.done = self.done;
        Ok(task)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_needs_a_title_and_a_valid_due_date() {
        let mut f = TaskForm::new(0, None);
        assert_eq!(f.build(Zone::UTC), Err(FormError::EmptyTitle));
        f.title = "Pay rent".into();
        assert!(f.build(Zone::UTC).unwrap().due.is_none());
        f.has_due = true;
        f.due_date = "soon".into();
        assert_eq!(f.build(Zone::UTC), Err(FormError::BadDue));
        f.due_date = "2026-12-05".into();
        assert!(f.build(Zone::UTC).unwrap().due.is_some());
    }

    #[test]
    fn finishing_a_task_stamps_it_and_reopening_clears_the_stamp() {
        let mut f = TaskForm::new(0, None);
        f.title = "x".into();
        f.done = true;
        let done = f.build(Zone::UTC).unwrap();
        assert!(done.done && done.completed_at.is_some());
        let mut again = TaskForm::from_task(0, &done, Zone::UTC);
        again.done = false;
        let open = again.build(Zone::UTC).unwrap();
        assert!(!open.done && open.completed_at.is_none());
    }
}
