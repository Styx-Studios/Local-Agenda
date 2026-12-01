//! The app's own entry in the Craft App Suite, as `craft-update` knows apps.
//!
//! The entry lives in the single source `Styx-Studios-Crates/local-libs`
//! (`crates/update/src/suite.rs`) and reaches this repository through the mirror under
//! `libs/craft-libs/crates/update` (never edited here).

use craft_update::App;

/// This app, as its releases and installers know it.
pub const APP: App = craft_update::suite::LOCALAGENDA;
