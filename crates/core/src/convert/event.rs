use chrono::Duration;

use super::{Common, ORIGIN_PROP, apply_common, exdates_of, reminders_of, sequence_of, set_text, set_when, stamp, text_opt, when_of};
use crate::ics::{Component, Prop, parse_duration_secs, unescape_text};
use crate::{Event, When};

/// The model of one `VEVENT`; `None` when it has no usable `DTSTART` or `UID`.
pub fn read(c: &Component) -> Option<Event> {
    let uid = c.text("UID").filter(|u| !u.trim().is_empty())?;
    let start = when_of(c, "DTSTART")?;
    let end = when_of(c, "DTEND").or_else(|| {
        let secs = parse_duration_secs(&c.prop("DURATION")?.value)?;
        Some(start.plus(Duration::try_seconds(secs)?))
    });
    Some(Event {
        uid,
        file: None,
        title: c.text("SUMMARY").unwrap_or_default(),
        start,
        end,
        location: text_opt(c, "LOCATION"),
        notes: text_opt(c, "DESCRIPTION"),
        recurrence: c.prop("RRULE").map(|p| p.value.trim().to_string()).filter(|r| !r.is_empty()),
        exdates: exdates_of(c),
        reminders: reminders_of(c),
        cancelled: c.prop("STATUS").is_some_and(|p| p.value.trim().eq_ignore_ascii_case("CANCELLED")),
        origin: c.prop(ORIGIN_PROP).map(|p| unescape_text(&p.value)).filter(|o| !o.is_empty()),
        sequence: sequence_of(c),
        last_modified: when_of(c, "LAST-MODIFIED"),
    })
}

/// Patch (or add) the main `VEVENT` of `root`; returns whether anything changed.
pub fn apply(root: &mut Component, ev: &Event, now: &When) -> bool {
    let at = root.children.iter().position(|c| c.name == "VEVENT" && c.prop("RECURRENCE-ID").is_none());
    let at = at.unwrap_or_else(|| {
        root.children.push(Component::new("VEVENT"));
        root.children.len() - 1
    });
    let Some(c) = root.children.get_mut(at) else { return false };
    let old = read(c).filter(|o| o.uid == ev.uid);
    let old_common = old.as_ref().map(common);
    let mut changed = apply_common(c, &ev.uid, old_common.as_ref(), &common(ev));
    let is_new = old.is_none();
    let differs = |f: &dyn Fn(&Event) -> bool| is_new || old.as_ref().is_some_and(f);
    if differs(&|o| o.start != ev.start) {
        c.set(ev.start.to_prop("DTSTART"));
        changed = true;
    }
    if differs(&|o| o.end != ev.end) {
        c.remove("DURATION");
        set_when(c, "DTEND", ev.end.as_ref());
        changed = true;
    }
    if differs(&|o| o.location != ev.location) {
        set_text(c, "LOCATION", ev.location.as_deref());
        changed = true;
    }
    if differs(&|o| o.exdates != ev.exdates) {
        c.remove("EXDATE");
        for x in &ev.exdates {
            c.props.push(x.to_prop("EXDATE"));
        }
        changed = true;
    }
    if differs(&|o| o.cancelled != ev.cancelled) {
        if ev.cancelled {
            c.set(Prop::new("STATUS", "CANCELLED"));
        } else {
            c.remove("STATUS");
        }
        changed = true;
    }
    if changed {
        stamp(c, old.as_ref().map(|o| o.sequence), now);
    }
    changed
}

fn common(e: &Event) -> Common<'_> {
    Common { title: &e.title, notes: e.notes.as_deref(), recurrence: e.recurrence.as_deref(), reminders: &e.reminders, origin: e.origin.as_deref() }
}
