//! Reading the JSON arguments of a tool: every value is checked, and the error says which one.

use chrono::NaiveTime;
use localagenda_core::{When, Zone};
use serde_json::Value;

use crate::Args;

pub fn str_arg<'a>(a: &'a Args, key: &str) -> Result<Option<&'a str>, String> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(format!("`{key}` must be a string")),
    }
}

pub fn req_str<'a>(a: &'a Args, key: &str) -> Result<&'a str, String> {
    str_arg(a, key)?.filter(|s| !s.trim().is_empty()).ok_or_else(|| format!("missing `{key}`"))
}

pub fn bool_arg(a: &Args, key: &str) -> Result<Option<bool>, String> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(format!("`{key}` must be true or false")),
    }
}

pub fn when_arg(a: &Args, key: &str, zone: Zone) -> Result<Option<When>, String> {
    match str_arg(a, key)? {
        None => Ok(None),
        Some(s) => When::parse_input(s, zone)
            .map(Some)
            .ok_or_else(|| format!("`{key}`: `{s}` is not a date (2026-12-31) or a time (2026-12-31T14:30 or with an offset)")),
    }
}

pub(crate) fn clock_arg(a: &Args, key: &str, default: &str) -> Result<NaiveTime, String> {
    let s = str_arg(a, key)?.unwrap_or(default);
    NaiveTime::parse_from_str(s, "%H:%M").map_err(|_| format!("`{key}`: `{s}` is not a time like 09:00"))
}

pub(crate) fn int_arg(a: &Args, key: &str, default: i64) -> Result<i64, String> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v.as_i64().ok_or_else(|| format!("`{key}` must be a whole number")),
    }
}

pub(crate) fn calendar_arg(a: &Args) -> Result<Option<&str>, String> {
    str_arg(a, "calendar")
}
