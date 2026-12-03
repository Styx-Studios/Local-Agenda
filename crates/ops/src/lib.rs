#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]
//! The operations on calendars that agents use: the MCP server and the CLI subcommands of
//! `localagenda-cli`, and the AI chat of the window. Each operation takes an [`Agenda`] and a JSON
//! object of arguments and returns JSON, so all of them run exactly the same code.
//!
//! What an [`Agenda`] does with a write is its own business: the CLI's session writes the folder
//! at once; the window records the change, shows it to the user, and only then sends it to its
//! calendar thread. Every write here is marked with the agenda's origin (`X-LOCALAGENDA-ORIGEM`)
//! and nothing is deleted: cancelling moves the file to the trash.

mod args;
mod edit;
pub mod json;
mod pick;
mod read;
mod tools;
mod write;

use localagenda_core::{Item, Loaded, Zone};
use serde_json::{Map, Value};

pub use args::{bool_arg, req_str, str_arg, when_arg};
pub use pick::{check_writable, find, select, writable};
pub use read::{find_free_slots, list_calendars, list_conflicts, list_events, list_tasks};
pub use tools::{Tool, call, tools};
pub use write::{cancel_event, complete_task, create_event, create_task, move_event, update_event};

pub type Args = Map<String, Value>;
pub type Out = Result<Value, String>;

/// What the operations need to know of one calendar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalMeta {
    pub id: String,
    pub name: String,
    pub color: Option<String>,
    /// The folder, for people (`list_calendars` shows it).
    pub folder: String,
    /// The name of the folder itself, which also picks the calendar.
    pub folder_name: Option<String>,
    pub writable: bool,
}

/// The calendars the operations work on. Calendars are addressed by their position in
/// [`Agenda::calendars`].
pub trait Agenda {
    fn zone(&self) -> Zone;
    /// The mark written to `X-LOCALAGENDA-ORIGEM` by every change (`None`: a person, no mark).
    fn origin(&self) -> Option<&str>;
    fn calendars(&self) -> Vec<CalMeta>;
    /// What is in the calendar now.
    fn load(&self, cal: usize) -> Result<Loaded, String>;
    /// Creates or updates `item`; returns it as it is (or will be) on disk.
    fn save(&self, cal: usize, item: &Item) -> Result<Item, String>;
    /// Moves an item's file to the trash; returns its name there.
    fn trash(&self, cal: usize, file: &str) -> Result<String, String>;
    /// Why a calendar that is not writable is not (ends the "read-only" error).
    fn read_only_reason(&self) -> &str {
        ""
    }
}
