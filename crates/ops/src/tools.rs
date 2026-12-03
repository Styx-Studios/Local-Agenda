//! The tools: name, description, the JSON schema of the arguments, whether they only read, and the
//! operation behind each. The MCP server lists them as they are; the window's AI is told the same
//! names and arguments.

use serde_json::{Map, Value, json};

use crate::{Agenda, Args, Out};

type Op = fn(&dyn Agenda, &Args) -> Out;

/// Tool name, description, properties, required, whether it only reads, and what it runs.
pub struct Tool {
    pub name: &'static str,
    pub about: &'static str,
    pub props: Value,
    pub required: &'static [&'static str],
    pub read_only: bool,
    pub run: Op,
}

const TIME: &str = "A date (2026-12-31) or a time (2026-12-31T14:30, in the server's time zone, or with Z/offset).";

/// Every tool, in the order the MCP server lists them.
pub fn tools() -> Vec<Tool> {
    let cal =
        json!({"type": "string", "description": "Calendar id, name or folder name. Optional when there is one calendar (reads default to all)."});
    let id = json!({"type": "string", "description": "The item id (`id` in the lists)."});
    let text = |d: &str| json!({"type": "string", "description": d});
    let mins =
        json!({"type": "array", "items": {"type": "integer"}, "description": "Reminders, in minutes before the start (15 = 15 minutes before)."});
    let event_fields = |extra: Value| {
        let mut p = json!({
            "calendar": cal, "title": text("Title"), "start": text(TIME), "all_day": {"type": "boolean", "description": "An all-day event (then start/end are dates and `end` is the last day, inclusive)."},
            "end": text("End; omit to keep the length (update) or for a point/one-day event (create)."), "location": text("Place; empty text clears it."),
            "notes": text("Notes; empty text clears them."), "recurrence": text("RFC 5545 RRULE value, e.g. FREQ=WEEKLY;BYDAY=MO;COUNT=10; empty text clears it."),
            "reminders_minutes": mins,
        });
        if let (Some(p), Some(e)) = (p.as_object_mut(), extra.as_object()) {
            p.extend(e.clone());
        }
        p
    };
    vec![
        Tool {
            name: "list_calendars",
            about: "The calendars this server can see: id, name, folder, whether it can be written, item and conflict counts, and the time zone.",
            props: json!({}),
            required: &[],
            read_only: true,
            run: crate::list_calendars,
        },
        Tool {
            name: "list_events",
            about: "Events (recurrences expanded) between `from` and `to`, in time order. All-day events show their last day as `end`.",
            props: json!({"calendar": cal, "from": text(TIME), "to": text("Exclusive end; a date includes that whole day. Default: from + 7 days.")}),
            required: &["from"],
            read_only: true,
            run: crate::list_events,
        },
        Tool {
            name: "find_free_slots",
            about: "Free stretches on one day (timed events block; all-day events do not), across all calendars unless one is named.",
            props: json!({"calendar": cal, "day": text("The date, 2026-12-31"), "from": text("Start of the window, HH:MM (default 08:00)"), "to": text("End of the window, HH:MM (default 20:00)"), "min_minutes": {"type": "integer", "description": "Shortest slot to report (default 30)"}}),
            required: &["day"],
            read_only: true,
            run: crate::find_free_slots,
        },
        Tool {
            name: "create_event",
            about: "Create an event. Marked as made by this agent.",
            props: event_fields(json!({})),
            required: &["title", "start"],
            read_only: false,
            run: crate::create_event,
        },
        Tool {
            name: "update_event",
            about: "Change fields of an event; absent fields stay. A new `start` without `end` keeps the length. Marked as changed by this agent.",
            props: event_fields(json!({"id": id})),
            required: &["id"],
            read_only: false,
            run: crate::update_event,
        },
        Tool {
            name: "move_event",
            about: "Move an event to a new `start` (and `end`; without it the length is kept).",
            props: json!({"id": id, "calendar": cal, "start": text(TIME), "end": text(TIME), "all_day": {"type": "boolean"}}),
            required: &["id", "start"],
            read_only: false,
            run: crate::move_event,
        },
        Tool {
            name: "cancel_event",
            about: "Cancel an event: its file goes to the calendar's .lixeira (trash) folder; nothing is deleted for good.",
            props: json!({"id": id, "calendar": cal}),
            required: &["id"],
            read_only: false,
            run: crate::cancel_event,
        },
        Tool {
            name: "list_tasks",
            about: "Tasks, open ones first by due date.",
            props: json!({"calendar": cal, "include_done": {"type": "boolean", "description": "Also list completed tasks (default false)"}}),
            required: &[],
            read_only: true,
            run: crate::list_tasks,
        },
        Tool {
            name: "create_task",
            about: "Create a task. Marked as made by this agent.",
            props: json!({"calendar": cal, "title": text("Title"), "due": text(TIME), "notes": text("Notes"), "priority": {"type": "integer", "description": "1 (highest) to 9"}, "recurrence": text("RRULE value"), "reminders_minutes": mins}),
            required: &["title"],
            read_only: false,
            run: crate::create_task,
        },
        Tool {
            name: "complete_task",
            about: "Mark a task done (or open again with undo=true).",
            props: json!({"id": id, "calendar": cal, "undo": {"type": "boolean"}}),
            required: &["id"],
            read_only: false,
            run: crate::complete_task,
        },
        Tool {
            name: "list_conflicts",
            about: "Items with conflict copies left by a sync tool (Syncthing, OneDrive, Drive): each lists every version and the suggested one. Nothing is merged or removed.",
            props: json!({"calendar": cal}),
            required: &[],
            read_only: true,
            run: crate::list_conflicts,
        },
    ]
}

impl Tool {
    /// The JSON schema of the arguments.
    pub fn input_schema(&self) -> Value {
        json!({"type": "object", "properties": self.props, "required": self.required, "additionalProperties": false})
    }

    /// The argument names this tool takes.
    pub fn arg_names(&self) -> Vec<&str> {
        self.props.as_object().map(|p| p.keys().map(String::as_str).collect()).unwrap_or_default()
    }
}

/// Runs the tool `name` with `arguments` (a JSON object, or null for none). Unknown tools and
/// unknown arguments are errors, so a typo never passes silently.
pub fn call(s: &dyn Agenda, name: &str, arguments: &Value) -> Out {
    let Some(tool) = tools().into_iter().find(|t| t.name == name) else {
        return Err(format!("unknown tool `{name}`"));
    };
    let args: Args = match arguments {
        Value::Null => Map::new(),
        Value::Object(m) => m.clone(),
        _ => return Err(format!("{name}: arguments must be a JSON object")),
    };
    let known = tool.arg_names();
    if let Some(bad) = args.keys().find(|k| !known.contains(&k.as_str())) {
        return Err(format!("{name}: unknown argument `{bad}` (it takes: {})", known.join(", ")));
    }
    (tool.run)(s, &args)
}
