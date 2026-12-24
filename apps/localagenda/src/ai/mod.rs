//! The AI chat: the suite's BYOK panel (`craft-ai-ui` over `local-ai`), acting on the calendars
//! through the same operations as the MCP server (`localagenda-ops`).
//!
//! The promises: nothing leaves the computer until the user saved a connection and asked
//! something; the model never changes a calendar by itself (its writes become a proposal the user
//! reads and applies); an applied proposal goes through the calendar thread like any other change,
//! carries the connection's name in `X-LOCALAGENDA-ORIGEM`, and is undone in one step. Whether
//! something changed is said by the app, never by the model's prose: an answer that brings no
//! change to apply gets the app's own "Nothing was changed" line ([`Unchanged`]) as the panel's note
//! under it, whatever it claims; the note never goes back to the model.

pub mod backend;
#[cfg(not(test))]
mod live;
mod panel;
pub mod planner;
pub mod turn;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};

use craft_ai_ui as ai_ui;
use local_ai::{Connection, Msg};

use self::backend::Backend;
use self::planner::{Planned, Planner};
use crate::app::LocalApp;
use crate::worker::{BatchKind, Change, Cmd};
use crate::{i18n, tl};

pub use panel::{chat_panel, settings_dialog};

/// The id of the one saved connection (also its keychain account).
const AI_CONNECTION_ID: &str = "localagenda";

/// What the model proposed and the user has not applied or discarded yet.
#[derive(Debug, Default)]
pub struct Proposal {
    pub planned: Vec<Planned>,
    pub problems: Vec<String>,
}

/// Why the last answer left the calendars as they were: the app's own line under it, so prose
/// that claims a change ("task created") never stands alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unchanged {
    /// The answer brought no change the app could plan.
    NoChange,
    /// No calendar here accepts changes (none is open, or every one is read-only).
    NoWritableCalendar,
}

impl Unchanged {
    pub fn text(self) -> &'static str {
        match self {
            Self::NoChange => tl!("Nothing was changed: this answer proposes no change to your calendars."),
            Self::NoWritableCalendar => {
                tl!("Nothing was changed: no calendar here accepts changes. Add one with New calendar... or Add a calendar folder...")
            }
        }
    }

    /// A plain question changes nothing either: only the missing calendar is a warning.
    pub fn tone(self) -> ai_ui::NoteTone {
        match self {
            Self::NoChange => ai_ui::NoteTone::Quiet,
            Self::NoWritableCalendar => ai_ui::NoteTone::Warning,
        }
    }
}

/// The request in flight.
struct Running {
    rx: Receiver<Result<String, String>>,
    cancelled: Arc<AtomicBool>,
    messages: Vec<Msg>,
    round: u8,
}

pub struct Ai {
    backend: Arc<dyn Backend>,
    connection: Option<Connection>,
    /// Whether the saved connection was read (once, when the AI is first opened: never at start).
    loaded: bool,
    pub open: bool,
    pub settings_open: bool,
    connections: ai_ui::ConnectionsPanel,
    pub panel: ai_ui::ChatPanel,
    system_lang: String,
    context: Option<String>,
    /// What the context was built from (store generation, range, selection, today), so it is only
    /// rebuilt when one of them changes, not every frame.
    context_key: Option<(u64, chrono::NaiveDate, chrono::NaiveDate, Option<usize>, chrono::NaiveDate)>,
    fetching: Option<Receiver<Result<Vec<String>, String>>>,
    running: Option<Running>,
    pub proposal: Option<Proposal>,
    /// The changes that take back the last applied proposal (the chat's Undo and Ctrl+Z).
    pub applied: Option<Vec<(PathBuf, Change)>>,
}

impl Default for Ai {
    fn default() -> Self {
        #[cfg(not(test))]
        let backend = live::LiveBackend;
        #[cfg(test)]
        let backend = backend::Canned::new(&[]);
        Self::new(Arc::new(backend))
    }
}

impl Ai {
    pub fn new(backend: Arc<dyn Backend>) -> Self {
        let mut panel = ai_ui::ChatPanel::default();
        panel.set_policy(ai_ui::WindowPolicy { turns: ai_ui::Turns::LastN(8), total_budget_chars: turn::CONTEXT_BUDGET + 12_000 });
        Self {
            backend,
            connection: None,
            loaded: false,
            open: false,
            settings_open: false,
            connections: ai_ui::ConnectionsPanel::default(),
            panel,
            system_lang: String::new(),
            context: None,
            context_key: None,
            fetching: None,
            running: None,
            proposal: None,
            applied: None,
        }
    }

    /// Reads the saved connection, once (the first time the AI is opened).
    pub fn load(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        match self.backend.connections() {
            Ok(all) => self.connection = all.into_iter().next(),
            Err(e) => log::warn!("the AI connections could not be read: {e}"),
        }
    }

    /// The connection in use, set by the tests (the form saves through the keychain).
    #[cfg(test)]
    pub fn use_connection(&mut self, connection: Option<Connection>) {
        self.connection = connection;
        self.loaded = true;
    }

    pub fn connection(&self) -> Option<&Connection> {
        self.connection.as_ref()
    }

    pub fn busy(&self) -> bool {
        self.running.is_some()
    }

    /// Whether closing now would lose a request on its way (it ends by itself: every step of it has a time limit), a
    /// proposal on the screen or a connection being filled in. A proposal in a closed panel does not count: nothing
    /// would show what is waited for. (What is typed in the chat is the panel's own, and it does not tell.)
    pub fn has_open_work(&self) -> bool {
        let form = &self.connections;
        let filling =
            self.settings_open && form.open && (!form.key.is_empty() || form.draft != self.connection.as_ref().map(draft_of).unwrap_or_default());
        let proposed = self.open && self.proposal.as_ref().is_some_and(|p| !p.planned.is_empty());
        self.busy() || proposed || filling
    }

    /// The mark the AI's changes carry in `X-LOCALAGENDA-ORIGEM`: the connection's name.
    pub fn origin(&self) -> Option<String> {
        self.connection.as_ref().map(|c| if c.label.trim().is_empty() { c.provider.clone() } else { c.label.clone() })
    }

    fn save_connection(&mut self, draft: ai_ui::ConnectionDraft, key: String) {
        let connection = connection_of(&draft);
        match self.backend.save(&connection, &key) {
            Ok(()) => {
                // A request or a proposal made under the old connection would carry its name.
                if let Some(running) = self.running.take() {
                    running.cancelled.store(true, Ordering::Relaxed);
                }
                self.proposal = None;
                self.connection = Some(connection);
                self.panel.clear();
                self.connections.saved();
                self.settings_open = false;
            }
            Err(e) => self.connections.failed(e),
        }
    }

    fn fetch_models(&mut self, draft: ai_ui::ConnectionDraft, key: String) {
        if self.fetching.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let backend = self.backend.clone();
        let connection = connection_of(&draft);
        let spawned = std::thread::Builder::new().name("localagenda-ai-models".into()).spawn(move || {
            let _ = tx.send(backend.models(&connection, &key));
        });
        if spawned.is_ok() {
            self.fetching = Some(rx);
        }
    }

    /// Polls the model list fetch. Called every frame.
    fn tick_models(&mut self) {
        let Some(rx) = &self.fetching else { return };
        match rx.try_recv() {
            Ok(Ok(models)) => {
                self.connections.models = models;
                self.fetching = None;
            }
            Ok(Err(e)) => {
                self.connections.failed(e);
                self.fetching = None;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.fetching = None,
        }
    }
}

fn presets() -> Vec<ai_ui::Preset> {
    local_ai::PROVIDERS.iter().map(|p| ai_ui::Preset { id: p.id.to_owned(), label: p.label.to_owned(), base_url: p.base_url.to_owned() }).collect()
}

fn draft_of(c: &Connection) -> ai_ui::ConnectionDraft {
    ai_ui::ConnectionDraft { provider: c.provider.clone(), base_url: c.base_url.clone(), model: c.model.clone() }
}

fn connection_of(draft: &ai_ui::ConnectionDraft) -> Connection {
    let label = local_ai::provider(&draft.provider).map(|p| p.label.to_owned()).unwrap_or_else(|| draft.provider.clone());
    Connection {
        id: AI_CONNECTION_ID.to_owned(),
        provider: draft.provider.clone(),
        label,
        base_url: draft.base_url.trim().to_string(),
        model: draft.model.trim().to_string(),
    }
}

impl LocalApp {
    /// Opens (or closes) the chat; the first opening reads the saved connection.
    pub fn toggle_ai(&mut self) {
        self.ai.load();
        self.ai.open = !self.ai.open;
    }

    /// Opens the connections form.
    pub fn open_ai_settings(&mut self) {
        self.ai.load();
        self.ai.settings_open = true;
    }

    /// The calendar new items go to, as an id the operations understand.
    fn target_id(&self) -> Option<String> {
        let slot = self.store.slots.get(self.target_calendar()?)?;
        slot.snapshot.as_ref().map(|s| s.info.id.clone())
    }

    /// Hands the panel the system prompt (once per language) and the window as context.
    fn prepare_ai(&mut self) {
        let code = i18n::code();
        if self.ai.system_lang != code {
            self.ai.panel.set_system(turn::system(i18n::name_of(code)));
            self.ai.system_lang = code.to_string();
        }
        let (from, to) = self.range();
        let key = (self.store.generation, from, to, self.selected(), self.today);
        if self.ai.context_key == Some(key) {
            return;
        }
        self.ai.context_key = Some(key);
        let only = self.selected().and_then(|i| self.store.slots.get(i)).and_then(|s| s.snapshot.as_ref()).map(|s| s.info.id.clone());
        let target = self.target_id();
        let planner = Planner::new(&self.store, self.zone, None);
        let text = turn::context(&planner, self.today, (from, to), only.as_deref(), target.as_deref());
        if self.ai.context.as_deref() != Some(text.as_str()) {
            let label = tl!("the calendar on screen").to_string();
            let source = ai_ui::ContextSource::new(ai_ui::ContextKind::Custom, label, text.clone(), turn::CONTEXT_BUDGET, ai_ui::Side::Head);
            self.ai.panel.set_context(Some(source));
            self.ai.context = Some(text);
        }
    }

    /// Asks the model what the composer holds (or a test's question).
    pub fn ai_send(&mut self, ctx: &egui::Context) {
        if self.ai.busy() {
            return;
        }
        let Some(lines) = self.ai.panel.take_request() else { return };
        if self.ai.connection().is_none() {
            // Nothing leaves the computer without a connection the user saved; the failure offers
            // the way to the connections form.
            self.ai.panel.finish_unconfigured(tl!("No AI connection yet. Open the AI settings and add one."));
            return;
        }
        self.ai.proposal = None;
        let messages = lines
            .into_iter()
            .map(|line| match line.role {
                ai_ui::Role::System => Msg::System(line.text),
                ai_ui::Role::User => Msg::User(line.text),
                ai_ui::Role::Assistant => Msg::Assistant(line.text),
            })
            .collect();
        self.ai_spawn(ctx, messages, 1);
    }

    /// Asks a question the composer did not type (the tests drive the whole path with it).
    #[cfg(test)]
    pub fn ai_ask(&mut self, ctx: &egui::Context, question: &str) {
        self.ai.open = true;
        self.prepare_ai();
        if self.ai.panel.ask(question) {
            self.ai_send(ctx);
        }
    }

    fn ai_spawn(&mut self, ctx: &egui::Context, messages: Vec<Msg>, round: u8) {
        let Some(connection) = self.ai.connection().cloned() else { return };
        let (tx, rx) = std::sync::mpsc::channel();
        let backend = self.ai.backend.clone();
        let cancelled = Arc::new(AtomicBool::new(false));
        let ctx = ctx.clone();
        let sent = messages.clone();
        let spawned = std::thread::Builder::new().name("localagenda-ai".into()).spawn(move || {
            // The answer is read whole: its JSON part is not for the chat.
            let result = backend.stream(&connection, &sent, &mut |_| {});
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        match spawned {
            Ok(_) => self.ai.running = Some(Running { rx, cancelled, messages, round }),
            Err(e) => self.ai.panel.finish(Err(i18n::tr_fmt("The AI request could not start: {error}", &[("error", &e.to_string())]))),
        }
    }

    /// Stops waiting: the answer is dropped when it arrives (the client has no abort).
    pub fn ai_stop(&mut self) {
        if let Some(running) = self.ai.running.take() {
            running.cancelled.store(true, Ordering::Relaxed);
        }
        self.ai.panel.stopped();
    }

    /// Polls the model and the model list. Called every frame.
    pub fn ai_tick(&mut self, ctx: &egui::Context) {
        self.ai.tick_models();
        let Some(running) = &self.ai.running else { return };
        let result = match running.rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(tl!("The AI request stopped unexpectedly.").to_string()),
        };
        let Some(running) = self.ai.running.take() else { return };
        if running.cancelled.load(Ordering::Relaxed) {
            return;
        }
        match result {
            Ok(answer) => self.ai_answer(ctx, answer, running.messages, running.round),
            Err(e) => self.ai.panel.finish(Err(e)),
        }
    }

    /// Reads an answer: reads go back to the model, writes become the proposal.
    fn ai_answer(&mut self, ctx: &egui::Context, answer: String, mut messages: Vec<Msg>, round: u8) {
        let (prose, calls) = turn::split(&answer);
        if calls.is_empty() {
            self.ai.panel.finish(Ok(prose));
            self.note_unchanged();
            return;
        }
        let target = self.target_id();
        let planner = Planner::new(&self.store, self.zone, self.ai.origin());
        let outcome = turn::run(&planner, &calls, target.as_deref());
        drop(planner);
        if !outcome.reads.is_empty() && round < turn::MAX_ROUNDS {
            messages.push(Msg::Assistant(answer));
            messages.push(Msg::User(turn::results_message(&outcome)));
            self.ai_spawn(ctx, messages, round + 1);
            return;
        }
        let mut outcome = outcome;
        if !outcome.reads.is_empty() {
            // The last round still asked to read: what it wanted to write was not planned.
            outcome.problems.push(tl!("The AI kept asking to read; ask again, more precisely.").to_string());
        }
        let shown = if prose.is_empty() { tl!("Here is what I propose.").to_string() } else { prose };
        let unchanged = outcome.planned.is_empty();
        if !outcome.planned.is_empty() || !outcome.problems.is_empty() {
            self.ai.proposal = Some(Proposal { planned: outcome.planned, problems: outcome.problems });
        }
        self.ai.panel.finish(Ok(shown));
        if unchanged {
            self.note_unchanged();
        }
    }

    /// Puts the app's own "Nothing was changed" line under the answer just finished.
    fn note_unchanged(&mut self) {
        let reason = self.unchanged_reason();
        // `false` only with an empty roll, which a finished answer never leaves: its question is there.
        let _under_a_turn = self.ai.panel.set_note(reason.text(), reason.tone());
    }

    /// Why an answer changed nothing: no calendar takes changes, or the answer brought none.
    fn unchanged_reason(&self) -> Unchanged {
        if self.target_calendar().is_none() { Unchanged::NoWritableCalendar } else { Unchanged::NoChange }
    }

    /// Applies the proposal: one batch through the calendar thread, undoable in one step.
    pub fn ai_apply(&mut self) {
        let Some(proposal) = self.ai.proposal.take() else { return };
        let changes: Vec<(PathBuf, Change)> = proposal.planned.into_iter().map(|p| (p.path, p.change)).collect();
        if !changes.is_empty() {
            self.ai.applied = None;
            self.send(Cmd::Batch { changes, kind: BatchKind::Ai });
        }
    }
}
