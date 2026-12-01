//! The time zone the user lives in: the one `TZ` names, or UTC.

use chrono_tz::Tz;

/// The zone used for floating times, all-day boundaries and for showing instants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Zone(pub Tz);

impl Zone {
    pub const UTC: Zone = Zone(Tz::UTC);

    /// A zone by IANA name (`America/Sao_Paulo`); a leading `:` (POSIX style) is accepted.
    pub fn named(name: &str) -> Option<Zone> {
        name.trim().trim_start_matches(':').parse::<Tz>().ok().map(Zone)
    }

    /// The zone of the `TZ` environment variable. Unset or unknown means UTC: the tool never
    /// guesses the machine's zone, so a server and a phone agree.
    pub fn from_env() -> Zone {
        std::env::var("TZ").ok().and_then(|v| Zone::named(&v)).unwrap_or(Zone::UTC)
    }

    pub fn name(&self) -> &'static str {
        self.0.name()
    }
}

impl Default for Zone {
    fn default() -> Self {
        Zone::UTC
    }
}
