//! The AI chat: a fake connection answers with tool calls; what it proposes is shown first, lands
//! in the folder only when applied (marked with the connection's name), and goes away in one undo.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use local_ai::{Connection, Msg};

use super::suite::{AI, click_bar, press, ready};
use super::{app_with, fixture, harness, shot};
use crate::ai::backend::Canned;
use craft_ai_ui::NoteTone;

use crate::ai::{Ai, Unchanged};
use crate::app::LocalApp;
use crate::prefs::WindowSize;

const ORIGIN: &str = "Test AI";

fn connection() -> Connection {
    Connection {
        id: "localagenda".into(),
        provider: "custom".into(),
        label: ORIGIN.into(),
        base_url: "http://127.0.0.1:9/v1".into(),
        model: "canned".into(),
    }
}

/// The app on `cal` with a fake connection that answers `answers` in turn.
fn with_ai(name: &str, cal: &Path, answers: &[&str], width: f32, height: f32) -> (Harness<'static, LocalApp>, Arc<Canned>) {
    with_ai_on(name, &[cal], answers, width, height)
}

/// The app on `cals` (maybe none) with a fake connection that answers `answers` in turn.
fn with_ai_on(name: &str, cals: &[&Path], answers: &[&str], width: f32, height: f32) -> (Harness<'static, LocalApp>, Arc<Canned>) {
    let backend = Arc::new(Canned::new(answers));
    let mut app = app_with(name, cals);
    app.ai = Ai::new(backend.clone());
    app.ai.use_connection(Some(connection()));
    app.ai.open = true;
    let mut h = harness(app, width, height);
    h.run_steps(3);
    (h, backend)
}

fn ask(h: &mut Harness<'_, LocalApp>, question: &str) {
    let ctx = h.ctx.clone();
    h.state_mut().ai_ask(&ctx, question);
    let end = Instant::now() + Duration::from_secs(20);
    while h.state().ai.busy() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(5));
        h.state_mut().ai_tick(&ctx);
    }
    h.run_steps(3);
}

/// Runs frames until the calendar thread has answered everything.
fn settle(h: &mut Harness<'_, LocalApp>) {
    h.run_steps(2);
    h.state_mut().store.settle();
    h.run_steps(3);
}

/// The text of the `.ics` files directly in `dir` (not the trash) that mention `needle`.
fn files_with(dir: &Path, needle: &str) -> Vec<String> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "ics"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter(|text| text.contains(needle))
        .collect()
}

const ADD: &str = "I propose adding the checkup on Friday.\n```json\n{\"tool_calls\":[{\"name\":\"create_event\",\"arguments\":{\"title\":\"Checkup\",\"start\":\"2026-12-04T15:00\",\"end\":\"2026-12-04T16:00\"}}]}\n```";

#[test]
fn an_added_event_is_shown_first_lands_with_the_origin_and_ctrl_z_removes_it() {
    let cal = fixture("ai-add");
    let (mut h, backend) = with_ai("ai-add", &cal, &[ADD], 1100.0, 700.0);
    let before = h.state().store.items(0).len();
    ask(&mut h, "Put a checkup on Friday at 3pm");

    // What the model was told: the tools and the window (today, the events on screen).
    let sent = backend.calls();
    let Some(Msg::System(system)) = sent[0].first() else { panic!("no system prompt: {sent:?}") };
    assert!(system.contains("- create_event("), "{system}");
    assert!(sent[0].iter().any(|m| matches!(m, Msg::User(t) | Msg::System(t) if t.contains("Today: 2026-12-02") && t.contains("Dentist"))));

    // Shown before anything is written.
    let summary = h.state().ai.proposal.as_ref().map(|p| p.planned.iter().map(|x| x.summary.clone()).collect::<Vec<_>>()).unwrap_or_default();
    assert_eq!(summary, vec!["New event: Checkup · 2026-12-04 15:00–16:00 · Work".to_string()]);
    assert!(files_with(&cal, "SUMMARY:Checkup").is_empty(), "nothing is written before Apply");
    assert!(h.get_all_by_label("I propose adding the checkup on Friday.").count() > 0, "the prose shows without its JSON");
    shot(&mut h, "ai-proposal");

    h.get_by_label("Apply").click();
    settle(&mut h);
    let written = files_with(&cal, "SUMMARY:Checkup");
    assert_eq!(written.len(), 1, "applied once");
    assert!(written[0].contains(&format!("X-LOCALAGENDA-ORIGEM:{ORIGIN}")), "{}", written[0]);
    assert_eq!(h.state().store.items(0).len(), before + 1);
    assert!(h.state().toast.as_ref().is_some_and(|t| t.undo.is_some()), "the bar offers Undo");

    press(&mut h, egui::Key::Z, egui::Modifiers::COMMAND);
    settle(&mut h);
    assert!(files_with(&cal, "SUMMARY:Checkup").is_empty(), "Ctrl+Z took it out of the calendar");
    assert_eq!(h.state().store.items(0).len(), before);
    assert!(h.state().ai.applied.is_none(), "the undo is used up");
}

#[test]
fn a_read_goes_back_to_the_model_and_the_move_is_undone_from_the_chat() {
    let cal = fixture("ai-move");
    let read = r#"{"tool_calls":[{"name":"list_events","arguments":{"from":"2026-12-01","to":"2026-12-31"}}]}"#;
    let mv = r#"Moving the dentist. {"tool_calls":[{"name":"move_event","arguments":{"id":"dentist","start":"2026-12-04T15:00"}}]}"#;
    let (mut h, backend) = with_ai("ai-move", &cal, &[read, mv], 1100.0, 700.0);
    ask(&mut h, "Move my dentist to Friday 3pm");

    let sent = backend.calls();
    assert_eq!(sent.len(), 2, "the read went back to the model");
    let Some(Msg::User(results)) = sent[1].last() else { panic!("{:?}", sent[1]) };
    assert!(results.contains("Results of your read tools") && results.contains("\"dentist\""), "{results}");
    let summary = h.state().ai.proposal.as_ref().map(|p| p.planned[0].summary.clone()).unwrap_or_default();
    assert_eq!(summary, "Move: Dentist to 2026-12-04 15:00–16:00");

    h.get_by_label("Apply").click();
    settle(&mut h);
    let moved = files_with(&cal, "UID:dentist");
    assert!(moved[0].contains("20261204T150000") && moved[0].contains(&format!("X-LOCALAGENDA-ORIGEM:{ORIGIN}")), "{}", moved[0]);

    // The chat keeps its own Undo after the bar's offer is gone.
    h.state_mut().toast = None;
    h.run_steps(2);
    h.get_by_label("Undo").click();
    settle(&mut h);
    let back = files_with(&cal, "UID:dentist");
    assert!(back[0].contains("20261203T143000") && !back[0].contains("X-LOCALAGENDA-ORIGEM"), "{}", back[0]);
}

#[test]
fn discarding_writes_nothing() {
    let cal = fixture("ai-discard");
    let (mut h, _) = with_ai("ai-discard", &cal, &[ADD], 1100.0, 700.0);
    ask(&mut h, "Put a checkup on Friday");
    h.get_by_label("Discard").click();
    settle(&mut h);
    assert!(h.state().ai.proposal.is_none());
    assert!(files_with(&cal, "SUMMARY:Checkup").is_empty());
}

#[test]
fn a_call_that_cannot_be_planned_says_why() {
    let cal = fixture("ai-bad-id");
    let bad = r#"{"tool_calls":[{"name":"cancel_event","arguments":{"id":"nope"}}]}"#;
    let (mut h, _) = with_ai("ai-bad-id", &cal, &[bad], 1100.0, 700.0);
    ask(&mut h, "Cancel it");
    let p = h.state().ai.proposal.as_ref().expect("a proposal with the problem");
    assert!(p.planned.is_empty());
    assert!(p.problems[0].contains("no item with id `nope`"), "{:?}", p.problems);
    assert!(h.query_by_label("Apply").is_none(), "nothing to apply");
}

#[test]
fn without_a_connection_nothing_leaves_the_computer() {
    let cal = fixture("ai-none");
    let (mut h, backend) = with_ai("ai-none", &cal, &[ADD], 1100.0, 700.0);
    h.state_mut().ai.use_connection(None);
    ask(&mut h, "Put a checkup on Friday");
    assert!(backend.calls().is_empty(), "no request without a connection");
    assert!(h.get_all_by_label("No AI connection yet. Open the AI settings and add one.").count() > 0);
}

#[test]
fn without_a_connection_the_failure_opens_the_connections_form() {
    let cal = fixture("ai-none-set-up");
    let (mut h, backend) = with_ai("ai-none-set-up", &cal, &[ADD], 1100.0, 700.0);
    h.state_mut().ai.use_connection(None);
    ask(&mut h, "Put a checkup on Friday");
    assert!(backend.calls().is_empty(), "no request without a connection");
    assert!(!h.state().ai.settings_open);

    h.get_by_label("Set up").click();
    h.run_steps(3);
    assert!(h.state().ai.settings_open, "the failure's button opens the connections form");
    h.get_by_label("API key");
}

#[test]
fn the_apps_line_sits_under_the_answer_and_never_goes_back_to_the_model() {
    let cal = fixture("ai-note-history");
    let claim = "Done: the task \"Call Ana\" is created.";
    let (mut h, backend) = with_ai("ai-note-history", &cal, &[claim, "Nothing else."], 1100.0, 700.0);
    ask(&mut h, "Create a task to call Ana");

    let answer = h.get_by_label(claim).rect();
    let note = h.get_by_label(Unchanged::NoChange.text()).rect();
    assert!(note.min.y >= answer.max.y, "the line is drawn under the answer: {note:?} vs {answer:?}");

    ask(&mut h, "Anything else?");
    let calls = backend.calls();
    let second = calls.get(1).expect("the second question went out");
    let answers: Vec<&str> = second.iter().filter_map(|m| if let Msg::Assistant(t) = m { Some(t.as_str()) } else { None }).collect();
    assert_eq!(answers, [claim], "the earlier answer goes back as the model wrote it");
    assert!(
        !second.iter().any(|m| matches!(m, Msg::User(t) | Msg::System(t) | Msg::Assistant(t) if t.contains(Unchanged::NoChange.text()))),
        "the app's line never reaches the model: {second:?}"
    );
}

#[test]
fn the_ai_button_and_the_palette_open_the_chat() {
    let mut h = ready("ai-button");
    assert!(!h.state().ai.open);
    click_bar(&mut h, AI);
    assert!(h.state().ai.open);
    h.state_mut().run_command(&egui::Context::default(), "ai.chat");
    assert!(!h.state().ai.open);
    h.state_mut().run_command(&egui::Context::default(), "ai.connections");
    assert!(h.state().ai.settings_open);
}

#[test]
fn the_chat_its_proposal_and_the_connections_form_fit_the_smallest_window() {
    let cal = fixture("ai-small");
    let [w, hgt] = WindowSize::MIN;
    let (mut h, _) = with_ai("ai-small", &cal, &[ADD], w, hgt);
    ask(&mut h, "Put a checkup on Friday");
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, hgt));
    for label in ["Apply", "Discard", "Send"] {
        let rect = h.get_by_label(label).rect();
        assert!(window.contains_rect(rect), "{label} at {rect:?} leaves the {w}x{hgt} window");
    }
    shot(&mut h, "ai-small");

    h.state_mut().ai.settings_open = true;
    h.run_steps(4);
    for label in ["API key", "Save", "Cancel"] {
        let rect = h.get_by_label(label).rect();
        assert!(window.contains_rect(rect), "{label} at {rect:?} leaves the {w}x{hgt} window");
    }
    shot(&mut h, "ai-connections-small");
}

#[test]
fn a_proposal_never_overwrites_what_changed_after_it_was_made() {
    let cal = fixture("ai-stale");
    let mv = r#"{"tool_calls":[{"name":"move_event","arguments":{"id":"dentist","start":"2026-12-04T15:00"}}]}"#;
    let (mut h, _) = with_ai("ai-stale", &cal, &[mv], 1100.0, 700.0);
    ask(&mut h, "Move my dentist to Friday 3pm");
    // A sync tool renames the event before the user applies.
    crate::testutil::write_event(&cal, "dentist", "Dentist (Dr. Reis)", "20261203T143000", "20261203T153000");
    h.get_by_label("Apply").click();
    settle(&mut h);
    let now = files_with(&cal, "UID:dentist");
    assert!(now[0].contains("SUMMARY:Dentist (Dr. Reis)") && now[0].contains("20261203T143000"), "{}", now[0]);
    assert!(h.state().store.failure.as_deref().is_some_and(|f| f.contains("changed since the AI read it")));
}

#[test]
fn two_changes_to_one_item_in_one_answer_are_refused() {
    let cal = fixture("ai-twice");
    let twice = r#"{"tool_calls":[{"name":"cancel_event","arguments":{"id":"dentist"}},{"name":"cancel_event","arguments":{"id":"dentist"}}]}"#;
    let (mut h, _) = with_ai("ai-twice", &cal, &[twice], 1100.0, 700.0);
    ask(&mut h, "Cancel the dentist");
    let p = h.state().ai.proposal.as_ref().expect("a proposal");
    assert_eq!(p.planned.len(), 1);
    assert!(p.problems[0].contains("one change per item"), "{:?}", p.problems);
}

#[test]
fn a_read_only_calendar_gets_no_proposal() {
    let cal = fixture("ai-read-only");
    localagenda_core::Calendar::open(&cal).and_then(|mut c| c.set_read_only(true)).unwrap();
    let mv = r#"{"tool_calls":[{"name":"move_event","arguments":{"id":"dentist","start":"2026-12-04T15:00"}}]}"#;
    let (mut h, backend) = with_ai("ai-read-only", &cal, &[mv], 1100.0, 700.0);
    ask(&mut h, "Move my dentist to Friday 3pm");
    let sent = backend.calls();
    assert!(sent[0].iter().any(|m| matches!(m, Msg::User(t) | Msg::System(t) if t.contains("read-only)"))), "the context says so");
    let p = h.state().ai.proposal.as_ref().expect("the refusal is shown");
    assert!(p.planned.is_empty());
    assert!(p.problems[0].contains("read-only"), "{:?}", p.problems);
}

/// The text of every `.ics` file under `dir`, to tell that nothing was written.
fn all_files(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "ics"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .collect();
    out.sort();
    out
}

#[test]
fn an_answer_that_claims_a_change_without_one_gets_the_apps_nothing_changed_line() {
    let cal = fixture("ai-claims");
    let before = all_files(&cal);
    let (mut h, _) = with_ai("ai-claims", &cal, &["Done: the task \"Call Ana\" is created.", ADD], 1100.0, 700.0);
    ask(&mut h, "Create a task to call Ana");

    // The model's claim shows, but the app says what really happened, and nothing was written.
    assert!(h.get_all_by_label("Done: the task \"Call Ana\" is created.").count() > 0);
    assert_eq!(h.state().ai.panel.note(), Some((Unchanged::NoChange.text(), NoteTone::Quiet)));
    assert!(h.get_all_by_label(Unchanged::NoChange.text()).count() > 0, "the app's own line is on screen");
    assert!(h.state().ai.proposal.is_none() && h.query_by_label("Apply").is_none());
    assert_eq!(all_files(&cal), before, "nothing was written");
    shot(&mut h, "ai-unchanged");

    // A real proposal gets no such line: the one shown stays under the earlier answer only.
    ask(&mut h, "Put a checkup on Friday");
    assert_eq!(h.state().ai.panel.note(), None);
    assert_eq!(h.get_all_by_label(Unchanged::NoChange.text()).count(), 1, "only the earlier answer has the line");
    assert!(h.query_by_label("Apply").is_some());
}

#[test]
fn without_a_calendar_the_model_is_told_it_cannot_change_anything_and_the_app_says_so() {
    let (mut h, backend) = with_ai_on("ai-no-calendar", &[], &["Tarefa criada."], 1100.0, 700.0);
    ask(&mut h, "Crie uma tarefa para ligar para a Ana");

    let sent = backend.calls();
    assert!(
        sent[0].iter().any(|m| matches!(m, Msg::User(t) | Msg::System(t) if t.contains(crate::ai::turn::NO_WRITABLE_CALENDAR))),
        "the context says no calendar takes changes: {sent:?}"
    );
    assert_eq!(h.state().ai.panel.note(), Some((Unchanged::NoWritableCalendar.text(), NoteTone::Warning)));
    assert!(h.get_all_by_label(Unchanged::NoWritableCalendar.text()).count() > 0);
}

#[test]
fn a_write_with_no_calendar_open_is_refused_with_the_real_reason() {
    let create = r#"Creating it. {"tool_calls":[{"name":"create_task","arguments":{"title":"Call Ana"}}]}"#;
    let (mut h, _) = with_ai_on("ai-no-calendar-write", &[], &[create], 1100.0, 700.0);
    ask(&mut h, "Create a task to call Ana");
    let p = h.state().ai.proposal.as_ref().expect("the refusal is shown");
    assert!(p.planned.is_empty());
    assert!(p.problems[0].contains("no calendar is open"), "{:?}", p.problems);
    assert_eq!(h.state().ai.panel.note(), Some((Unchanged::NoWritableCalendar.text(), NoteTone::Warning)));
    assert!(h.query_by_label("Apply").is_none());
}

#[test]
fn a_read_only_calendar_alone_is_told_to_the_model_as_unchangeable() {
    let cal = fixture("ai-read-only-alone");
    localagenda_core::Calendar::open(&cal).and_then(|mut c| c.set_read_only(true)).unwrap();
    let (mut h, backend) = with_ai("ai-read-only-alone", &cal, &["Event added."], 1100.0, 700.0);
    ask(&mut h, "Add a checkup on Friday");
    let sent = backend.calls();
    assert!(sent[0].iter().any(|m| matches!(m, Msg::User(t) | Msg::System(t) if t.contains(crate::ai::turn::NO_WRITABLE_CALENDAR))));
    assert_eq!(h.state().ai.panel.note(), Some((Unchanged::NoWritableCalendar.text(), NoteTone::Warning)));
}
