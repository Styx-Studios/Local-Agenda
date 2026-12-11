//! Which calendar a call is about: by id, name or folder name; the one to write to; the item with
//! an id.

use localagenda_core::Item;

use crate::{Agenda, CalMeta};

fn by_name(cals: &[CalMeta], name: &str) -> Result<usize, String> {
    let lower = name.to_lowercase();
    cals.iter()
        .position(|c| c.id == name)
        .or_else(|| {
            cals.iter().position(|c| c.name.to_lowercase() == lower || c.folder_name.as_deref().map(str::to_lowercase).as_deref() == Some(&lower))
        })
        .ok_or_else(|| format!("no calendar `{name}`; list_calendars shows the ones available"))
}

/// The calendars a question covers: the named one, or all.
pub fn select(s: &dyn Agenda, name: Option<&str>) -> Result<Vec<usize>, String> {
    let cals = s.calendars();
    match name.filter(|n| !n.is_empty()) {
        Some(n) => Ok(vec![by_name(&cals, n)?]),
        None => Ok((0..cals.len()).collect()),
    }
}

/// The calendar to write to: the named one, or the only one there is (none open is its own error).
/// Refuses read-only ones.
pub fn writable(s: &dyn Agenda, name: Option<&str>) -> Result<usize, String> {
    let cals = s.calendars();
    let cal = match name.filter(|n| !n.is_empty()) {
        Some(n) => by_name(&cals, n)?,
        None => match cals.len() {
            0 => return Err("no calendar is open: the user has to add or create one first".into()),
            1 => 0,
            _ => return Err("several calendars are open: name one in `calendar`".into()),
        },
    };
    check_writable(s, cal)?;
    Ok(cal)
}

pub fn check_writable(s: &dyn Agenda, cal: usize) -> Result<(), String> {
    match s.calendars().get(cal) {
        Some(c) if c.subscription.is_some() => {
            Err(format!("calendar `{}` is a subscription (read-only): it changes only when the app refreshes it from its link", c.name))
        }
        Some(c) if c.read_only => Err(format!("calendar `{}` is read-only (marked in its calendar.json); nothing in it can be changed", c.name)),
        Some(c) if !c.writable => Err(format!("calendar `{}` is read-only{}", c.name, s.read_only_reason())),
        Some(_) => Ok(()),
        None => Err("no such calendar".into()),
    }
}

/// Find an item by `UID` in the named calendar or in all of them.
pub fn find(s: &dyn Agenda, uid: &str, name: Option<&str>) -> Result<(usize, Item), String> {
    let mut hits = Vec::new();
    for cal in select(s, name)? {
        hits.extend(s.load(cal)?.items.into_iter().filter(|i| i.uid() == uid).map(|i| (cal, i)));
    }
    match hits.len() {
        0 => Err(format!("no item with id `{uid}`")),
        1 => hits.into_iter().next().ok_or_else(|| "no item".to_string()),
        _ => Err(format!("id `{uid}` exists in several calendars: name one in `calendar`")),
    }
}
