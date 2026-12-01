//! Single-file `.ics`: bring items in from another app (or an agent's `criar_calendario`), and
//! write a calendar or one item out to share.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::convert::ORIGIN_PROP;
use crate::ics::{self, Component, Prop, escape_text};
use crate::{Calendar, Error, Result, ids};

/// What an import did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportReport {
    /// File names created in the calendar.
    pub created: Vec<String>,
    /// UIDs already in the calendar: left as they are, never overwritten.
    pub skipped: Vec<String>,
    pub warnings: Vec<String>,
}

impl Calendar {
    /// Add the events and tasks of an `.ics` text as one file per `UID`. An item whose `UID` the
    /// calendar already has is skipped. `origin` marks the new items as made by an agent.
    pub fn import_ics(&self, text: &str, origin: Option<&str>) -> Result<ImportReport> {
        let (top, warnings) = ics::parse(text);
        let mut report = ImportReport { warnings, ..ImportReport::default() };
        let known: Vec<String> = self.load(None)?.items.iter().map(|i| i.uid().to_string()).collect();
        for cal in top.iter().filter(|c| c.name == "VCALENDAR") {
            let zones: Vec<&Component> = cal.children_named("VTIMEZONE").collect();
            let mut groups: BTreeMap<String, Vec<Component>> = BTreeMap::new();
            for c in cal.children.iter().filter(|c| c.name == "VEVENT" || c.name == "VTODO") {
                let mut c = c.clone();
                let uid = match c.text("UID").filter(|u| !u.trim().is_empty()) {
                    Some(u) => u,
                    None => {
                        let u = ids::new_id();
                        c.set(Prop::new("UID", u.clone()));
                        u
                    }
                };
                if let Some(o) = origin {
                    c.set(Prop::new(ORIGIN_PROP, escape_text(o)));
                }
                groups.entry(uid).or_default().push(c);
            }
            for (uid, parts) in groups {
                if known.contains(&uid) {
                    report.skipped.push(uid);
                    continue;
                }
                let mut root = Component::new("VCALENDAR");
                root.props.push(cal.prop("VERSION").cloned().unwrap_or_else(|| Prop::new("VERSION", "2.0")));
                root.props.push(cal.prop("PRODID").cloned().unwrap_or_else(|| Prop::new("PRODID", "-//Local Agenda//EN")));
                root.children.extend(zones.iter().map(|z| (*z).clone()));
                root.children.extend(parts);
                if crate::convert::read_item(&root).is_none() {
                    report.warnings.push(format!("{uid}: no usable start, not imported"));
                    continue;
                }
                let file = self.free_name(&uid)?;
                let path = self.path_of(&file)?;
                craft_atomic::atomic_write(&path, ics::to_string(&root).as_bytes()).map_err(|e| Error::io(&path, e))?;
                report.created.push(file);
            }
        }
        Ok(report)
    }

    /// The whole calendar (or only `files`) as one `.ics`, conflict copies left out.
    pub fn export_ics(&self, files: Option<&[String]>) -> Result<String> {
        let mut out = Component::new("VCALENDAR");
        out.props.push(Prop::new("VERSION", "2.0"));
        out.props.push(Prop::new("PRODID", "-//Local Agenda//EN"));
        out.props.push(Prop::new("X-WR-CALNAME", escape_text(&self.info.name)));
        let wanted: Vec<String> = match files {
            Some(f) => f.to_vec(),
            None => self.load(None)?.items.iter().filter_map(|i| i.file().map(str::to_string)).collect(),
        };
        let mut zones: Vec<Component> = Vec::new();
        let mut parts: Vec<Component> = Vec::new();
        for file in &wanted {
            let (root, _) = self.read_doc(file)?;
            for c in root.children {
                match c.name.as_str() {
                    "VTIMEZONE" if !zones.iter().any(|z| z.prop("TZID") == c.prop("TZID")) => zones.push(c),
                    "VEVENT" | "VTODO" => parts.push(c),
                    _ => {}
                }
            }
        }
        out.children = zones;
        out.children.extend(parts);
        Ok(ics::to_string(&out))
    }
}
