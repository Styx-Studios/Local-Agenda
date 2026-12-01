//! Between the iCalendar tree and the model.
//!
//! Reading never fails on odd data: what cannot be understood is left out of the model but stays
//! in the tree. Writing patches the tree the file was read into, touching only the properties
//! whose value changed, so every other property (and component) comes back as it was.

mod event;
mod task;

use crate::ics::{Component, Prop, escape_text, format_trigger, parse_duration_secs};
use crate::{Item, Reminder, When};

/// The property that marks an item as made or last changed by an agent.
pub const ORIGIN_PROP: &str = "X-LOCALAGENDA-ORIGEM";
const PRODID: &str = "-//Local Agenda//EN";

/// The item a `VCALENDAR` holds: its first `VEVENT` (or else `VTODO`) that is not an override of
/// one occurrence (`RECURRENCE-ID`).
pub fn read_item(root: &Component) -> Option<Item> {
    fn main<'a>(root: &'a Component, name: &str) -> Option<&'a Component> {
        root.children.iter().find(|c| c.name == name && c.prop("RECURRENCE-ID").is_none())
    }
    let main = |name: &str| main(root, name);
    main("VEVENT").and_then(event::read).map(Item::Event).or_else(|| main("VTODO").and_then(task::read).map(Item::Task))
}

/// Patch `root` so it describes `item`. Returns whether anything changed.
pub fn apply_item(root: &mut Component, item: &Item, now: &When) -> bool {
    match item {
        Item::Event(e) => event::apply(root, e, now),
        Item::Task(t) => task::apply(root, t, now),
    }
}

/// A new `VCALENDAR` for an item that has no file yet.
pub fn new_document(item: &Item, now: &When) -> Component {
    let mut root = Component::new("VCALENDAR");
    root.props.push(Prop::new("VERSION", "2.0"));
    root.props.push(Prop::new("PRODID", PRODID));
    apply_item(&mut root, item, now);
    root
}

/// The fields events and tasks share.
pub(crate) struct Common<'a> {
    pub title: &'a str,
    pub notes: Option<&'a str>,
    pub recurrence: Option<&'a str>,
    pub reminders: &'a [Reminder],
    pub origin: Option<&'a str>,
}

/// Patch the shared properties; returns whether any changed. `old` is `None` for a new component.
pub(crate) fn apply_common(c: &mut Component, uid: &str, old: Option<&Common>, new: &Common) -> bool {
    let mut changed = old.is_none();
    if old.is_none() {
        c.set(Prop::new("UID", uid));
    }
    if old.is_none_or(|o| o.title != new.title) {
        set_text(c, "SUMMARY", Some(new.title));
        changed = true;
    }
    if old.is_none_or(|o| o.notes != new.notes) {
        set_text(c, "DESCRIPTION", new.notes);
        changed = true;
    }
    if old.is_none_or(|o| o.recurrence != new.recurrence) {
        match new.recurrence {
            Some(r) => c.set(Prop::new("RRULE", r)),
            None => c.remove("RRULE"),
        }
        changed = true;
    }
    if old.is_none_or(|o| o.reminders != new.reminders) {
        set_reminders(c, new.reminders, new.title);
        changed = true;
    }
    if old.is_none_or(|o| o.origin != new.origin) {
        match new.origin {
            Some(o) => c.set(Prop::new(ORIGIN_PROP, escape_text(o))),
            None => c.remove(ORIGIN_PROP),
        }
        changed = true;
    }
    changed
}

/// Bump `SEQUENCE` and refresh `DTSTAMP`/`LAST-MODIFIED` after a real change.
pub(crate) fn stamp(c: &mut Component, old_sequence: Option<u32>, now: &When) {
    match old_sequence {
        Some(seq) => c.set(Prop::new("SEQUENCE", (seq + 1).to_string())),
        None => {
            c.set(Prop::new("SEQUENCE", "0"));
            c.set(now.to_prop("CREATED"));
        }
    }
    c.set(now.to_prop("DTSTAMP"));
    c.set(now.to_prop("LAST-MODIFIED"));
}

pub(crate) fn text_opt(c: &Component, name: &str) -> Option<String> {
    c.text(name).filter(|s| !s.is_empty())
}

pub(crate) fn set_text(c: &mut Component, name: &str, value: Option<&str>) {
    match value.filter(|v| !v.is_empty()) {
        Some(v) => c.set(Prop::new(name, escape_text(v))),
        None => c.remove(name),
    }
}

pub(crate) fn when_of(c: &Component, name: &str) -> Option<When> {
    c.prop(name).and_then(When::from_prop)
}

pub(crate) fn set_when(c: &mut Component, name: &str, value: Option<&When>) {
    match value {
        Some(w) => c.set(w.to_prop(name)),
        None => c.remove(name),
    }
}

pub(crate) fn sequence_of(c: &Component) -> u32 {
    c.prop("SEQUENCE").and_then(|p| p.value.trim().parse().ok()).unwrap_or(0)
}

pub(crate) fn exdates_of(c: &Component) -> Vec<When> {
    c.props_named("EXDATE").flat_map(When::list_from_prop).collect()
}

/// The relative alarms before the start; absolute ones and `RELATED=END` ones are not modeled.
pub(crate) fn reminders_of(c: &Component) -> Vec<Reminder> {
    c.children_named("VALARM").filter_map(modeled_alarm).collect()
}

fn modeled_alarm(a: &Component) -> Option<Reminder> {
    let t = a.prop("TRIGGER")?;
    if t.param("VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE-TIME")) || t.param("RELATED").is_some_and(|r| r.eq_ignore_ascii_case("END")) {
        return None;
    }
    let secs = parse_duration_secs(&t.value)?;
    Some(Reminder { minutes_before: i32::try_from(-secs / 60).ok()? })
}

fn set_reminders(c: &mut Component, reminders: &[Reminder], title: &str) {
    c.children.retain(|a| !(a.name == "VALARM" && modeled_alarm(a).is_some()));
    for r in reminders {
        let mut alarm = Component::new("VALARM");
        alarm.props.push(Prop::new("ACTION", "DISPLAY"));
        alarm.props.push(Prop::new("DESCRIPTION", escape_text(if title.is_empty() { "Reminder" } else { title })));
        alarm.props.push(Prop::new("TRIGGER", format_trigger(r.minutes_before)));
        c.children.push(alarm);
    }
}
