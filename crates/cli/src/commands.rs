//! The subcommands: thin wrappers that turn flags into the arguments of the shared operations
//! and print the result for a person (or as JSON with `--json`).

use chrono::Duration;
use localagenda_core::{Calendar, When, Zone};
use serde_json::{Map, Value};

use crate::args::Parsed;
use crate::session::{self, Session, default_cache};
use localagenda_ops::{self as ops, Args};

pub fn session(p: &Parsed, default_origin: Option<&str>) -> Result<Session, String> {
    let dirs: Vec<_> = p.values("calendar").iter().map(|d| session::path(d)).collect();
    let write: Vec<_> = p.values("write").iter().map(|d| session::path(d)).collect();
    if dirs.is_empty() && write.is_empty() {
        return Err("give at least one calendar folder with --calendar <dir>".into());
    }
    let cache = if p.has("no-cache") { None } else { p.one("cache").map(|c| session::path(&c)).or_else(default_cache) };
    Session::new(&dirs, &write, p.one("origin").as_deref().or(default_origin), cache)
}

fn emit(v: &Value, json: bool, human: impl FnOnce(&Value) -> String) -> Result<(), String> {
    let text = if json { serde_json::to_string_pretty(v).map_err(|e| e.to_string())? } else { human(v) };
    println!("{text}");
    Ok(())
}

fn rows(v: &Value, key: &str) -> Vec<Value> {
    v.get(key).and_then(Value::as_array).cloned().unwrap_or_default()
}

fn field(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

pub fn list(p: &Parsed) -> Result<(), String> {
    let s = session(p, None)?;
    let json = p.has("json");
    let mut a: Args = Map::new();
    if p.has("tasks") {
        a.insert("include_done".into(), p.has("include-done").into());
        let v = ops::list_tasks(&s, &a)?;
        return emit(&v, json, |v| {
            rows(v, "tasks")
                .iter()
                .map(|t| format!("{}  {}  [{}]", field(t, "due"), field(t, "title"), field(t, "calendar")))
                .collect::<Vec<_>>()
                .join("\n")
        });
    }
    let today = When::now().in_zone(s.zone).date();
    a.insert("from".into(), p.one("from").unwrap_or_else(|| today.to_string()).into());
    a.insert("to".into(), p.one("to").unwrap_or_else(|| (today + Duration::days(7)).to_string()).into());
    let v = ops::list_events(&s, &a)?;
    emit(&v, json, |v| {
        rows(v, "events")
            .iter()
            .map(|e| format!("{} -> {}  {}  [{}]", field(e, "start"), field(e, "end"), field(e, "title"), field(e, "calendar")))
            .collect::<Vec<_>>()
            .join("\n")
    })
}

pub fn add(p: &Parsed) -> Result<(), String> {
    let s = session(p, None)?;
    let mut a: Args = Map::new();
    for (flag, key) in [
        ("title", "title"),
        ("start", "start"),
        ("end", "end"),
        ("due", "due"),
        ("location", "location"),
        ("notes", "notes"),
        ("rrule", "recurrence"),
        ("priority", "priority"),
    ] {
        if let Some(v) = p.one(flag) {
            let value = if key == "priority" { v.parse::<u64>().map_or(Value::String(v), Into::into) } else { Value::String(v) };
            a.insert(key.into(), value);
        }
    }
    if p.has("all-day") {
        a.insert("all_day".into(), true.into());
    }
    let remind: Result<Vec<Value>, String> = p
        .values("remind")
        .iter()
        .map(|m| m.parse::<i64>().map(Into::into).map_err(|_| format!("--remind: `{m}` is not a number of minutes")))
        .collect();
    if !p.values("remind").is_empty() {
        a.insert("reminders_minutes".into(), Value::Array(remind?));
    }
    let v = if p.has("task") { ops::create_task(&s, &a)? } else { ops::create_event(&s, &a)? };
    emit(&v, p.has("json"), |v| format!("created {} {}", field(&v["created"], "kind"), field(&v["created"], "id")))
}

pub fn import(p: &Parsed) -> Result<(), String> {
    let s = session(p, None)?;
    let file = p.positional.first().cloned().or_else(|| p.one("file")).ok_or("usage: import <file.ics> --calendar <dir>")?;
    let entry = s.writable(None)?;
    let bytes = std::fs::read(&file).map_err(|e| format!("{file}: {e}"))?;
    let report = entry.cal.import_ics(&String::from_utf8_lossy(&bytes), s.origin.as_deref()).map_err(|e| e.to_string())?;
    let v = serde_json::to_value(&report).map_err(|e| e.to_string())?;
    emit(&v, p.has("json"), |_| {
        format!("imported {} item(s), skipped {} already there, {} warning(s)", report.created.len(), report.skipped.len(), report.warnings.len())
    })?;
    for w in &report.warnings {
        eprintln!("warning: {w}");
    }
    Ok(())
}

pub fn export(p: &Parsed) -> Result<(), String> {
    let dirs = p.values("calendar");
    let [dir] = dirs.as_slice() else { return Err("usage: export --calendar <dir> [--out file.ics]".into()) };
    let cal = Calendar::open(&session::path(dir)).map_err(|e| e.to_string())?;
    let text = cal.export_ics(None).map_err(|e| e.to_string())?;
    match p.one("out") {
        Some(out) => std::fs::write(&out, text).map_err(|e| format!("{out}: {e}")),
        None => {
            print!("{text}");
            Ok(())
        }
    }
}

pub fn conflicts(p: &Parsed) -> Result<(), String> {
    let s = session(p, None)?;
    let v = ops::list_conflicts(&s, &Map::new())?;
    emit(&v, p.has("json"), |v| {
        let list = rows(v, "conflicts");
        if list.is_empty() {
            return "no conflicts".to_string();
        }
        list.iter()
            .map(|c| {
                let files: Vec<String> = rows(c, "versions").iter().map(|x| field(x, "file")).collect();
                format!(
                    "[{}] {} {}: {} (suggested: {})",
                    field(c, "calendar"),
                    field(c, "kind"),
                    field(c, "id"),
                    files.join(" | "),
                    field(c, "suggested_file")
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    })
}

/// The zone line for `--help` and diagnostics.
pub fn zone_note() -> String {
    format!("time zone: {} (from TZ; UTC when TZ is unset)", Zone::from_env().name())
}
