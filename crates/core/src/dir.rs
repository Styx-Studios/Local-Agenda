//! One calendar folder behind a small trait, so the core never touches `std::fs` outside
//! [`FsDir`]. Android reaches folders only through SAF (no paths), and will implement [`Dir`]
//! over a callback interface; tests use [`crate::MemDir`].
//!
//! The surface is deliberately plain: names are `&str`, contents are bytes, an optional `sub`
//! names one level of subfolder (the trash). Implementations must refuse names that could leave
//! the folder (see [`check_name`]); the core checks the same at the name level before it calls.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::{Error, Result};

/// One entry of a folder listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    /// Last modification, seconds since the Unix epoch (0 when unknown).
    pub modified_secs: i64,
    /// Sub-second part of the modification time, in nanoseconds.
    pub modified_nanos: u32,
}

/// A calendar folder. `sub` is `None` for the folder itself or the name of one subfolder.
pub trait Dir: Send + Sync + fmt::Debug {
    /// Files and subfolders of the folder (or of `sub`); `NotFound` when `sub` does not exist.
    fn list(&self, sub: Option<&str>) -> io::Result<Vec<DirEntry>>;
    /// The entry called `name`, or `None` when there is none.
    fn stat(&self, sub: Option<&str>, name: &str) -> io::Result<Option<DirEntry>>;
    fn read(&self, sub: Option<&str>, name: &str) -> io::Result<Vec<u8>>;
    /// Create or replace a file all-or-nothing (temporary file plus rename).
    fn write(&self, sub: Option<&str>, name: &str, bytes: &[u8]) -> io::Result<()>;
    /// Move a file, possibly between the folder and a subfolder.
    fn rename(&self, from_sub: Option<&str>, from: &str, to_sub: Option<&str>, to: &str) -> io::Result<()>;
    fn copy(&self, from_sub: Option<&str>, from: &str, to_sub: Option<&str>, to: &str) -> io::Result<()>;
    fn remove(&self, sub: Option<&str>, name: &str) -> io::Result<()>;
    /// Create the subfolder; fine if it already exists.
    fn create_dir(&self, sub: &str) -> io::Result<()>;

    fn exists(&self, sub: Option<&str>, name: &str) -> io::Result<bool> {
        Ok(self.stat(sub, name)?.is_some())
    }
}

/// Refuse a file or subfolder name that is empty, climbs, or carries a separator.
pub fn check_name(name: &str) -> io::Result<()> {
    let bad = name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\', '\0']);
    if bad { Err(io::Error::new(io::ErrorKind::InvalidInput, format!("`{name}` is not a plain name"))) } else { Ok(()) }
}

/// A folder on the local disk.
#[derive(Debug, Clone)]
pub struct FsDir {
    root: PathBuf,
}

impl FsDir {
    /// An existing folder.
    pub fn open(root: &Path) -> Result<FsDir> {
        if !root.is_dir() {
            return Err(Error::NotFound(format!("{} is not a folder", root.display())));
        }
        Ok(FsDir { root: root.to_path_buf() })
    }

    /// The folder, created (with its parents) if needed.
    pub fn create(root: &Path) -> Result<FsDir> {
        fs::create_dir_all(root).map_err(|e| Error::io(root, e))?;
        Ok(FsDir { root: root.to_path_buf() })
    }

    fn base(&self, sub: Option<&str>) -> io::Result<PathBuf> {
        match sub {
            Some(s) => {
                check_name(s)?;
                Ok(self.root.join(s))
            }
            None => Ok(self.root.clone()),
        }
    }

    fn path(&self, sub: Option<&str>, name: &str) -> io::Result<PathBuf> {
        check_name(name)?;
        Ok(self.base(sub)?.join(name))
    }
}

fn entry_of(name: String, meta: &fs::Metadata) -> Option<DirEntry> {
    if !meta.is_file() && !meta.is_dir() {
        return None;
    }
    let since = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
    Some(DirEntry {
        name,
        is_dir: meta.is_dir(),
        size: meta.len(),
        modified_secs: since.map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0)),
        modified_nanos: since.map_or(0, |d| d.subsec_nanos()),
    })
}

impl Dir for FsDir {
    fn list(&self, sub: Option<&str>) -> io::Result<Vec<DirEntry>> {
        let rd = fs::read_dir(self.base(sub)?)?;
        let mut out = Vec::new();
        for e in rd.flatten() {
            let Ok(meta) = e.metadata() else { continue };
            out.extend(entry_of(e.file_name().to_string_lossy().into_owned(), &meta));
        }
        Ok(out)
    }

    fn stat(&self, sub: Option<&str>, name: &str) -> io::Result<Option<DirEntry>> {
        match fs::metadata(self.path(sub, name)?) {
            Ok(meta) => Ok(entry_of(name.to_string(), &meta)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn read(&self, sub: Option<&str>, name: &str) -> io::Result<Vec<u8>> {
        fs::read(self.path(sub, name)?)
    }

    fn write(&self, sub: Option<&str>, name: &str, bytes: &[u8]) -> io::Result<()> {
        craft_atomic::atomic_write(&self.path(sub, name)?, bytes)
    }

    fn rename(&self, from_sub: Option<&str>, from: &str, to_sub: Option<&str>, to: &str) -> io::Result<()> {
        fs::rename(self.path(from_sub, from)?, self.path(to_sub, to)?)
    }

    fn copy(&self, from_sub: Option<&str>, from: &str, to_sub: Option<&str>, to: &str) -> io::Result<()> {
        fs::copy(self.path(from_sub, from)?, self.path(to_sub, to)?).map(|_| ())
    }

    fn remove(&self, sub: Option<&str>, name: &str) -> io::Result<()> {
        fs::remove_file(self.path(sub, name)?)
    }

    fn create_dir(&self, sub: &str) -> io::Result<()> {
        fs::create_dir_all(self.base(Some(sub))?)
    }
}
