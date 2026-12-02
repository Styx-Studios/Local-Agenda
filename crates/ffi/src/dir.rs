//! The folder callback Kotlin implements, and the adapter that makes it the core's `Dir`.
//!
//! Foreign errors keep their kind across the boundary (`NotFound`, `InvalidInput`, anything else)
//! because the core treats a missing trash folder or file differently from a failed read.

use std::fmt;
use std::io;
use std::sync::Arc;

use localagenda_core::{Dir, DirEntry};

/// One entry of a folder listing (mirrors the core's `DirEntry`).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DirEntryRec {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    /// Last modification, seconds since the Unix epoch (0 when unknown).
    pub modified_secs: i64,
    /// Sub-second part of the modification time, in nanoseconds.
    pub modified_nanos: u32,
}

/// What a folder callback can fail with.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Error)]
pub enum DirError {
    NotFound { message: String },
    InvalidInput { message: String },
    Other { message: String },
}

impl fmt::Display for DirError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DirError::NotFound { message } | DirError::InvalidInput { message } | DirError::Other { message } => f.write_str(message),
        }
    }
}

impl std::error::Error for DirError {}

/// An exception that the foreign side did not map to a [`DirError`].
impl From<uniffi::UnexpectedUniFFICallbackError> for DirError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        DirError::Other { message: e.reason }
    }
}

impl From<DirError> for io::Error {
    fn from(e: DirError) -> Self {
        let kind = match e {
            DirError::NotFound { .. } => io::ErrorKind::NotFound,
            DirError::InvalidInput { .. } => io::ErrorKind::InvalidInput,
            DirError::Other { .. } => io::ErrorKind::Other,
        };
        io::Error::new(kind, e.to_string())
    }
}

/// A calendar folder implemented by the host (Kotlin over SAF). `sub` is `None` for the folder
/// itself or the name of one subfolder (the trash). Same contract as the core's `Dir`:
/// `write` replaces a file as atomically as the platform allows, `stat` of a missing entry is
/// `null`, and names that could leave the folder are refused with `InvalidInput`.
#[uniffi::export(with_foreign)]
pub trait DirCallback: Send + Sync {
    fn list(&self, sub: Option<String>) -> Result<Vec<DirEntryRec>, DirError>;
    fn stat(&self, sub: Option<String>, name: String) -> Result<Option<DirEntryRec>, DirError>;
    fn read(&self, sub: Option<String>, name: String) -> Result<Vec<u8>, DirError>;
    fn write(&self, sub: Option<String>, name: String, bytes: Vec<u8>) -> Result<(), DirError>;
    fn rename(&self, from_sub: Option<String>, from: String, to_sub: Option<String>, to: String) -> Result<(), DirError>;
    fn copy(&self, from_sub: Option<String>, from: String, to_sub: Option<String>, to: String) -> Result<(), DirError>;
    fn remove(&self, sub: Option<String>, name: String) -> Result<(), DirError>;
    fn create_dir(&self, sub: String) -> Result<(), DirError>;
}

/// The core's [`Dir`] over a [`DirCallback`].
pub(crate) struct CallbackDir {
    cb: Arc<dyn DirCallback>,
}

impl CallbackDir {
    pub(crate) fn new(cb: Arc<dyn DirCallback>) -> CallbackDir {
        CallbackDir { cb }
    }
}

impl fmt::Debug for CallbackDir {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CallbackDir")
    }
}

fn own(sub: Option<&str>) -> Option<String> {
    sub.map(str::to_string)
}

fn entry(r: DirEntryRec) -> DirEntry {
    DirEntry { name: r.name, is_dir: r.is_dir, size: r.size, modified_secs: r.modified_secs, modified_nanos: r.modified_nanos }
}

impl Dir for CallbackDir {
    fn list(&self, sub: Option<&str>) -> io::Result<Vec<DirEntry>> {
        Ok(self.cb.list(own(sub))?.into_iter().map(entry).collect())
    }

    fn stat(&self, sub: Option<&str>, name: &str) -> io::Result<Option<DirEntry>> {
        Ok(self.cb.stat(own(sub), name.to_string())?.map(entry))
    }

    fn read(&self, sub: Option<&str>, name: &str) -> io::Result<Vec<u8>> {
        Ok(self.cb.read(own(sub), name.to_string())?)
    }

    fn write(&self, sub: Option<&str>, name: &str, bytes: &[u8]) -> io::Result<()> {
        Ok(self.cb.write(own(sub), name.to_string(), bytes.to_vec())?)
    }

    fn rename(&self, from_sub: Option<&str>, from: &str, to_sub: Option<&str>, to: &str) -> io::Result<()> {
        Ok(self.cb.rename(own(from_sub), from.to_string(), own(to_sub), to.to_string())?)
    }

    fn copy(&self, from_sub: Option<&str>, from: &str, to_sub: Option<&str>, to: &str) -> io::Result<()> {
        Ok(self.cb.copy(own(from_sub), from.to_string(), own(to_sub), to.to_string())?)
    }

    fn remove(&self, sub: Option<&str>, name: &str) -> io::Result<()> {
        Ok(self.cb.remove(own(sub), name.to_string())?)
    }

    fn create_dir(&self, sub: &str) -> io::Result<()> {
        Ok(self.cb.create_dir(sub.to_string())?)
    }
}
