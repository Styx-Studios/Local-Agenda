//! The error the app sees; one variant per thing the UI treats differently.

use std::fmt;
use std::io;

use localagenda_core::Error;

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Error)]
pub enum AgendaError {
    /// A file, folder or item that is not there.
    NotFound { reason: String },
    /// Input the core refuses (bad time, unsafe name, no usable start, ...).
    Invalid { reason: String },
    /// Writing was refused.
    Refused { reason: String },
    /// The folder could not be read or written (the callback failed).
    Io { reason: String },
}

impl fmt::Display for AgendaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AgendaError::NotFound { reason } | AgendaError::Invalid { reason } | AgendaError::Refused { reason } | AgendaError::Io { reason } => {
                f.write_str(reason)
            }
        }
    }
}

impl std::error::Error for AgendaError {}

impl AgendaError {
    pub(crate) fn invalid(message: impl Into<String>) -> AgendaError {
        AgendaError::Invalid { reason: message.into() }
    }
}

impl From<Error> for AgendaError {
    fn from(e: Error) -> Self {
        let reason = e.to_string();
        match e {
            Error::Io { source, .. } if source.kind() == io::ErrorKind::NotFound => AgendaError::NotFound { reason },
            Error::Io { source, .. } if source.kind() == io::ErrorKind::InvalidInput => AgendaError::Invalid { reason },
            Error::Io { .. } => AgendaError::Io { reason },
            Error::Invalid(_) => AgendaError::Invalid { reason },
            Error::NotFound(_) => AgendaError::NotFound { reason },
            Error::Refused(_) => AgendaError::Refused { reason },
        }
    }
}
