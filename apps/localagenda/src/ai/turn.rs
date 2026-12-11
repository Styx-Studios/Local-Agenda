//! One turn of the AI: what the model is told (the tools, the window as context), how its answer is
//! read (prose plus an optional `tool_calls` object), and what the calls do. Read tools run at
//! once on the [`Planner`]; write tools only record changes for the user to apply.
//!
//! The suite's client has no native tool calling, so the tools travel as text: the model gets the
//! same names, descriptions and arguments the MCP server lists, and answers with one JSON object.

use chrono::NaiveDate;
use localagenda_ops::{Agenda, Args, tools};
use serde_json::{Map, Value, json};

use super::planner::{Planned, Planner};

/// Most model calls one question may take (reads, then the proposal).
pub const MAX_ROUNDS: u8 = 3;
/// The share of the request the window's context may take, in characters.
pub const CONTEXT_BUDGET: usize = 16_000;

/// One tool call the model asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub name: String,
    pub arguments: Value,
}

/// What the calls of one answer gave.
#[derive(Debug, Default)]
pub struct Outcome {
    /// The read tools' results, for the next message to the model.
    pub reads: Vec<String>,
    /// Write calls not run because reads came with them (the model proposes again after reading).
    pub held: usize,
    pub planned: Vec<Planned>,
    /// Calls that could not be planned, with the reason.
    pub problems: Vec<String>,
}

/// The system prompt: the tools and the rules, in the interface language.
pub fn system(language: &str) -> String {
    let mut list = String::new();
    for t in tools() {
        let required: Vec<&str> = t.required.to_vec();
        let args: Vec<String> = t.arg_names().iter().map(|a| if required.contains(a) { format!("{a}*") } else { (*a).to_string() }).collect();
        let kind = if t.read_only { "read" } else { "write" };
        list.push_str(&format!("- {}({}) [{kind}]: {}\n", t.name, args.join(", "), t.about));
    }
    format!(
        "You are the assistant inside Local Agenda, a calendar app that keeps everything on the user's computer. \
Answer in {language}, briefly.\n\n\
You can read and change the user's calendars with these tools (the same ones the app's MCP server offers; * = required):\n{list}\n\
Times are a date (2026-12-31) or a local time (2026-12-31T14:30) in the user's time zone. `calendar` is a calendar's id or name.\n\n\
To use tools, end your answer with ONE JSON object, exactly like:\n\
{{\"tool_calls\":[{{\"name\":\"move_event\",\"arguments\":{{\"id\":\"...\",\"start\":\"2026-12-05T15:00\"}}}}]}}\n\
Rules:\n\
- Read tools run at once and their results come back to you in the next message. When the context lacks what you need \
(events outside the visible range, done tasks), call read tools alone, without write tools in the same answer.\n\
- Write tools do not run when you call them: the app shows them to the user, who applies or discards them, and the app \
itself tells the user what changed. Never write that something was created, added, moved, changed, cancelled or deleted, \
not even after calling a write tool: say what you propose.\n\
- A change exists only as a write tool call in your answer. Without one nothing will change, so never describe a change as \
done or on its way.\n\
- When you cannot do what is asked (no calendar accepts changes, no tool does it), say so plainly and say what the user can \
do instead.\n\
- Use the ids from the context or from read results; never invent an id.\n\
- Without tool calls, just answer.\n\
The context below is what the window shows now: today, the visible range, the calendars, their events and open tasks."
    )
}

/// What the context says when no calendar accepts changes, so the model refuses instead of
/// pretending (the app shows its own "Nothing was changed" line as well).
pub const NO_WRITABLE_CALENDAR: &str = "No calendar here accepts changes (none is open, or every one is read-only): you cannot \
create or change anything now. Say so, and tell the user to add a calendar with New calendar... or Add a calendar folder... \
(in the File menu and in the sidebar).\n";

/// The window as the model's context: today, the range on screen, the calendars, and the events
/// and open tasks of the visible calendars (compact JSON, one per line, without empty fields).
pub fn context(planner: &Planner<'_>, today: NaiveDate, range: (NaiveDate, NaiveDate), only: Option<&str>, target: Option<&str>) -> String {
    let zone = planner.zone();
    let last = range.1.pred_opt().unwrap_or(range.1);
    let mut out =
        format!("Today: {} ({}). Time zone: {}.\nThe window shows {} to {}.\nCalendars:\n", today, today.format("%A"), zone.name(), range.0, last);
    for c in planner.calendars() {
        let default = if target == Some(c.id.as_str()) { ", where new items go unless the user names another" } else { "" };
        let access = if c.can_write() { "writable" } else { "read-only" };
        out.push_str(&format!("- {} (id {}, {access}{default})\n", c.name, c.id));
    }
    if !planner.calendars().iter().any(|c| c.can_write()) {
        out.push_str(NO_WRITABLE_CALENDAR);
    }
    let mut a: Args = Map::new();
    a.insert("from".into(), range.0.to_string().into());
    a.insert("to".into(), last.to_string().into());
    if let Some(cal) = only {
        a.insert("calendar".into(), cal.into());
    }
    out.push_str("Events in view:\n");
    push_rows(&mut out, localagenda_ops::list_events(planner, &a), "events");
    a.remove("from");
    a.remove("to");
    out.push_str("Open tasks:\n");
    push_rows(&mut out, localagenda_ops::list_tasks(planner, &a), "tasks");
    out
}

fn push_rows(out: &mut String, result: Result<Value, String>, key: &str) {
    match result {
        Ok(v) => {
            let rows = v.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
            if rows.is_empty() {
                out.push_str("(none)\n");
            }
            for row in rows {
                out.push_str(&compact(row).to_string());
                out.push('\n');
            }
        }
        Err(e) => out.push_str(&format!("(could not be read: {e})\n")),
    }
}

/// A row without its empty fields (null, empty list, false flags stay), to spend less budget.
fn compact(row: Value) -> Value {
    match row {
        Value::Object(map) => Value::Object(map.into_iter().filter(|(_, v)| !v.is_null() && v.as_array().is_none_or(|a| !a.is_empty())).collect()),
        other => other,
    }
}

/// Splits an answer into the prose for the chat and the tool calls of its `tool_calls` object.
pub fn split(answer: &str) -> (String, Vec<Call>) {
    for (at, _) in answer.match_indices('{') {
        let mut stream = serde_json::Deserializer::from_str(&answer[at..]).into_iter::<Value>();
        let Some(Ok(value)) = stream.next() else { continue };
        let Some(list) = value.get("tool_calls").and_then(Value::as_array) else { continue };
        let end = at + stream.byte_offset();
        let calls = list.iter().filter_map(call_of).collect();
        let prose = format!("{}{}", &answer[..at], &answer[end..]);
        return (tidy(&prose), calls);
    }
    (answer.trim().to_string(), Vec::new())
}

fn call_of(v: &Value) -> Option<Call> {
    let name = v.get("name")?.as_str()?.to_string();
    let arguments = match v.get("arguments") {
        // Some models send the arguments as a JSON text, as the OpenAI wire format does.
        Some(Value::String(s)) => serde_json::from_str(s).unwrap_or(Value::Null),
        Some(other) => other.clone(),
        None => Value::Null,
    };
    Some(Call { name, arguments })
}

/// The prose without the fence that held the JSON, and without blank edges.
fn tidy(prose: &str) -> String {
    let lines: Vec<&str> = prose.lines().filter(|l| !matches!(l.trim(), "```" | "```json" | "```JSON")).collect();
    lines.join("\n").trim().to_string()
}

/// Runs the calls: reads now; writes recorded on the planner (or held when reads came with them).
/// `target` is the calendar new items go to when the call names none.
pub fn run(planner: &Planner<'_>, calls: &[Call], target: Option<&str>) -> Outcome {
    let tools = tools();
    let kind = |name: &str| tools.iter().find(|t| t.name == name).map(|t| t.read_only);
    let reading = calls.iter().any(|c| kind(&c.name) == Some(true));
    let mut out = Outcome::default();
    for call in calls {
        match kind(&call.name) {
            None => out.problems.push(format!("{}: unknown tool", call.name)),
            Some(true) => {
                let result = localagenda_ops::call(planner, &call.name, &call.arguments).unwrap_or_else(|e| json!({ "error": e }));
                out.reads.push(format!("{} {} -> {}", call.name, call.arguments, result));
            }
            Some(false) if reading => out.held += 1,
            Some(false) => {
                let mut arguments = call.arguments.clone();
                if call.name.starts_with("create_")
                    && let (Some(map), Some(target)) = (arguments.as_object_mut(), target)
                    && map.get("calendar").is_none_or(Value::is_null)
                {
                    map.insert("calendar".into(), target.into());
                }
                if let Err(e) = localagenda_ops::call(planner, &call.name, &arguments) {
                    out.problems.push(format!("{}: {e}", call.name));
                }
            }
        }
    }
    out.planned = planner.take();
    out
}

/// The message that hands the read results back to the model.
pub fn results_message(outcome: &Outcome) -> String {
    let mut text = String::from("Results of your read tools:\n");
    for r in &outcome.reads {
        text.push_str(r);
        text.push('\n');
    }
    if outcome.held > 0 {
        text.push_str("Write tools sent together with reads were not run: propose them again now, with ids from these results.\n");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prose_and_the_calls_are_told_apart() {
        let answer = "I propose moving it.\n```json\n{\"tool_calls\":[{\"name\":\"move_event\",\"arguments\":{\"id\":\"a\",\"start\":\"2026-12-05T15:00\"}}]}\n```\n";
        let (prose, calls) = split(answer);
        assert_eq!(prose, "I propose moving it.");
        assert_eq!(calls, vec![Call { name: "move_event".into(), arguments: json!({"id": "a", "start": "2026-12-05T15:00"}) }]);
    }

    #[test]
    fn arguments_as_json_text_are_read_too() {
        let (_, calls) = split(r#"{"tool_calls":[{"name":"cancel_event","arguments":"{\"id\":\"x\"}"}]}"#);
        assert_eq!(calls[0].arguments, json!({"id": "x"}));
    }

    #[test]
    fn an_answer_without_calls_is_all_prose() {
        let (prose, calls) = split("You are free on {Friday} afternoon.");
        assert_eq!(prose, "You are free on {Friday} afternoon.");
        assert!(calls.is_empty());
    }

    #[test]
    fn the_prompt_forbids_claiming_a_change_and_asks_to_say_what_cannot_be_done() {
        let prompt = system("English");
        assert!(prompt.contains("Never write that something was created"), "{prompt}");
        assert!(prompt.contains("A change exists only as a write tool call"), "{prompt}");
        assert!(prompt.contains("When you cannot do what is asked"), "{prompt}");
    }

    #[test]
    fn the_prompt_lists_every_tool_of_the_mcp_server() {
        let prompt = system("English");
        for t in tools() {
            assert!(prompt.contains(&format!("- {}(", t.name)), "{}", t.name);
        }
    }
}
