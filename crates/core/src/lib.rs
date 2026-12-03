#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]
//! Local Agenda core: calendars, events and tasks stored as plain folders of `.ics` files.
//!
//! No UI and no translations live here; the API takes and returns simple types so the same
//! functions can be exposed to Kotlin (UniFFI) later. What the crate promises:
//!
//! - **A calendar is a folder** (vdir): one `.ics` per item, with a `UID`, plus `calendar.json`
//!   ([`Calendar`]). The folder can live anywhere a sync tool carries it.
//! - **Reading is tolerant.** A broken file is a [`Warning`], never an error; files that are not
//!   ours (`.stfolder`, `.stversions`, `~syncthing~*.tmp`, `.trashed-*`, notes) are ignored.
//! - **Writing is conservative.** Temporary file plus rename; an item that did not change is not
//!   rewritten; properties the app does not know are kept as they were ([`convert`]).
//! - **Conflict copies** of Syncthing, OneDrive and generic naming are found and both versions
//!   shown ([`Conflict`]); none is dropped.
//! - **Deleting moves to `.lixeira/`**; emptying it is its own call.
//! - **Agents are marked** with `X-LOCALAGENDA-ORIGEM`.
//! - **Recurrence** is expanded by the `rrule` crate, always with a limit ([`recur`]).
//! - **Folders sit behind [`Dir`]** (std: [`FsDir`]; memory: [`MemDir`]), so a platform without paths can plug in.
//! - **The index** ([`Index`]) caches parsed files outside the synced folders and can be rebuilt.
//! - **Read-only calendars** (`read_only` in `calendar.json`) refuse every change to their items.
//! - **Subscriptions** ([`subscribe`]) are read-only folders replaced by an `.ics` the app
//!   downloads; the core itself never touches the network.

mod conflicts;
pub mod convert;
mod dir;
mod dir_mem;
mod error;
mod folder;
pub mod ics;
mod ids;
mod index;
mod model;
pub mod names;
mod portable;
pub mod query;
pub mod recur;
mod store;
pub mod subscribe;
mod when;
mod zone;

pub use conflicts::{Conflict, Version};
pub use convert::ORIGIN_PROP;
pub use dir::{Dir, DirEntry, FsDir, check_name};
pub use dir_mem::MemDir;
pub use error::{Error, Result};
pub use folder::{Calendar, Loaded, Warning};
pub use ids::new_id;
pub use index::Index;
pub use model::{CalendarInfo, Event, Item, Reminder, Subscription, Task};
pub use names::ConflictKind;
pub use portable::ImportReport;
pub use store::Trashed;
pub use subscribe::{RefreshReport, SubscriptionStatus};
pub use when::When;
pub use zone::Zone;
