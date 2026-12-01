use super::{Common, ORIGIN_PROP, apply_common, reminders_of, sequence_of, set_when, stamp, text_opt, when_of};
use crate::ics::{Component, Prop, unescape_text};
use crate::{Task, When};

/// The model of one `VTODO`; `None` when it has no `UID`.
pub fn read(c: &Component) -> Option<Task> {
    let uid = c.text("UID").filter(|u| !u.trim().is_empty())?;
    let status = c.prop("STATUS").map(|p| p.value.trim().to_ascii_uppercase()).unwrap_or_default();
    let completed_at = when_of(c, "COMPLETED");
    Some(Task {
        uid,
        file: None,
        title: c.text("SUMMARY").unwrap_or_default(),
        notes: text_opt(c, "DESCRIPTION"),
        start: when_of(c, "DTSTART"),
        due: when_of(c, "DUE"),
        done: status == "COMPLETED" || completed_at.is_some(),
        completed_at,
        priority: c.prop("PRIORITY").and_then(|p| p.value.trim().parse::<u8>().ok()).filter(|p| (1..=9).contains(p)),
        recurrence: c.prop("RRULE").map(|p| p.value.trim().to_string()).filter(|r| !r.is_empty()),
        reminders: reminders_of(c),
        origin: c.prop(ORIGIN_PROP).map(|p| unescape_text(&p.value)).filter(|o| !o.is_empty()),
        sequence: sequence_of(c),
        last_modified: when_of(c, "LAST-MODIFIED"),
    })
}

/// Patch (or add) the main `VTODO` of `root`; returns whether anything changed.
pub fn apply(root: &mut Component, t: &Task, now: &When) -> bool {
    let at = root.children.iter().position(|c| c.name == "VTODO" && c.prop("RECURRENCE-ID").is_none());
    let at = at.unwrap_or_else(|| {
        root.children.push(Component::new("VTODO"));
        root.children.len() - 1
    });
    let Some(c) = root.children.get_mut(at) else { return false };
    let old = read(c).filter(|o| o.uid == t.uid);
    let old_common = old.as_ref().map(common);
    let mut changed = apply_common(c, &t.uid, old_common.as_ref(), &common(t));
    let is_new = old.is_none();
    let differs = |f: &dyn Fn(&Task) -> bool| is_new || old.as_ref().is_some_and(f);
    if differs(&|o| o.start != t.start) {
        set_when(c, "DTSTART", t.start.as_ref());
        changed = true;
    }
    if differs(&|o| o.due != t.due) {
        set_when(c, "DUE", t.due.as_ref());
        changed = true;
    }
    if differs(&|o| o.priority != t.priority) {
        match t.priority {
            Some(p) => c.set(Prop::new("PRIORITY", p.to_string())),
            None => c.remove("PRIORITY"),
        }
        changed = true;
    }
    if differs(&|o| o.done != t.done || o.completed_at != t.completed_at) {
        if t.done {
            c.set(Prop::new("STATUS", "COMPLETED"));
            c.set(Prop::new("PERCENT-COMPLETE", "100"));
            set_when(c, "COMPLETED", Some(t.completed_at.as_ref().unwrap_or(now)));
        } else {
            c.set(Prop::new("STATUS", "NEEDS-ACTION"));
            c.remove("PERCENT-COMPLETE");
            c.remove("COMPLETED");
        }
        changed = true;
    }
    if changed {
        stamp(c, old.as_ref().map(|o| o.sequence), now);
    }
    changed
}

fn common(t: &Task) -> Common<'_> {
    Common { title: &t.title, notes: t.notes.as_deref(), recurrence: t.recurrence.as_deref(), reminders: &t.reminders, origin: t.origin.as_deref() }
}
