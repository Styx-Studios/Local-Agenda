//! The error the app sees; one variant per thing the UI treats differently.

use std::fmt;
use std::io;

use localagenda_core::Error;

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Error)]
pub enum AgendaError {
    /// A file, folder or item that is not there.
    NotFound { message: String },
    /// Input the core refuses (bad time, unsafe name, no usable start, ...).
    Invalid { message: String },
    /// Writing was refused.
    Refused { message: String },
    /// The folder could not be read or written (the callback failed).
    Io { message: String },
}

impl fmt::Display for AgendaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AgendaError::NotFound { message } | AgendaError::Invalid { message } | AgendaError::Refused { message } | AgendaError::Io { message } => {
                f.write_str(message)
            }
        }
    }
}

impl std::error::Error for AgendaError {}

impl AgendaError {
    pub(crate) fn invalid(message: impl Into<String>) -> AgendaError {
        AgendaError::Invalid { message: message.into() }
    }
}

impl From<Error> for AgendaError {
    fn from(e: Error) -> Self {
        let message = e.to_string();
        match e {
            Error::Io { source, .. } if source.kind() == io::ErrorKind::NotFound => AgendaError::NotFound { message },
            Error::Io { source, .. } if source.kind() == io::ErrorKind::InvalidInput => AgendaError::Invalid { message },
            Error::Io { .. } => AgendaError::Io { message },
            Error::Invalid(_) => AgendaError::Invalid { message },
            Error::NotFound(_) => AgendaError::NotFound { message },
            Error::Refused(_) => AgendaError::Refused { message },
        }
    }
}
