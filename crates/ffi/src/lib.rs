#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
//! UniFFI bridge of `localagenda-core` for Local Agenda Android.
//!
//! The core never sees a path on Android (SAF gives none), so a calendar folder reaches Rust
//! through [`DirCallback`], a foreign trait that Kotlin implements over `DocumentsContract`; an
//! adapter makes it the core's `Dir`. Everything else is the core's own code: this crate only
//! translates types ([`records`]) and holds one open calendar ([`AgendaCalendar`]).
//!
//! # Time representation
//!
//! Every stored time crosses the boundary as a **wire string**, lossless against the `.ics`:
//!
//! | kind     | example                                  |
//! |----------|------------------------------------------|
//! | date     | `2026-12-01` (all-day)                   |
//! | floating | `2026-12-01T09:00:00` (reader's clock)   |
//! | zoned    | `2026-12-01T09:00:00[America/Sao_Paulo]` |
//! | UTC      | `2026-12-01T09:00:00Z`                   |
//!
//! Input also accepts RFC 3339 with an offset or fractional seconds (read as the instant, kept as
//! UTC) and `HH:MM` without seconds. Derived values (occurrences) carry the wire strings too, plus
//! `start_ms`/`end_ms` (epoch milliseconds of the instant in the zone asked for) so the UI can lay
//! them out without parsing. Zones are IANA names; an unknown name is an error.
//!
//! `panic = "abort"` in release: a panic inside the `.so` would take the process down anyway and
//! aborting avoids unwinding across FFI. Expected failures are [`AgendaError`]; no `unwrap`.

mod calendar;
mod dir;
mod error;
mod records;
mod wire;

pub use calendar::AgendaCalendar;
pub use dir::{DirCallback, DirEntryRec, DirError};
pub use error::AgendaError;
pub use records::*;

uniffi::setup_scaffolding!();

/// A fresh UID for a new event or task.
#[uniffi::export]
pub fn new_uid() -> String {
    localagenda_core::new_id()
}

/// Whether this build knows the time zone name (`America/Sao_Paulo`).
#[uniffi::export]
pub fn is_known_zone(name: String) -> bool {
    localagenda_core::Zone::named(&name).is_some()
}

/// The link a subscription fetches: `https://` only (`webcal://` rewritten); an error says why a
/// link is refused (`http://`, no host, credentials in it, ...).
#[uniffi::export]
pub fn subscription_url(input: String) -> Result<String, AgendaError> {
    Ok(localagenda_core::subscribe::subscription_url(&input)?)
}

/// The largest `.ics` the app downloads or reads, in bytes.
#[uniffi::export]
pub fn max_ics_bytes() -> u32 {
    u32::try_from(localagenda_core::subscribe::MAX_ICS_BYTES).unwrap_or(u32::MAX)
}
