//! An in-memory [`Dir`]: for tests of the core (and of bindings) without a disk. It is always
//! compiled (a few dozen lines, no dependencies) so integration tests and other crates can use it.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::dir::{Dir, DirEntry, check_name};

type Key = (String, String);

#[derive(Debug, Default)]
struct State {
    /// `(subfolder or "", name)` to content and the logical modification tick.
    files: BTreeMap<Key, (Vec<u8>, i64)>,
    dirs: BTreeSet<String>,
    tick: i64,
}

/// A folder held in memory. Each write advances a logical clock that serves as the modified time.
#[derive(Debug, Default)]
pub struct MemDir {
    state: Mutex<State>,
}

impl MemDir {
    pub fn new() -> MemDir {
        MemDir::default()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn key(sub: Option<&str>, name: &str) -> io::Result<Key> {
    check_name(name)?;
    if let Some(s) = sub {
        check_name(s)?;
    }
    Ok((sub.unwrap_or("").to_string(), name.to_string()))
}

fn missing(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("{what} not found"))
}

fn file_entry(name: &str, content: &[u8], tick: i64) -> DirEntry {
    DirEntry { name: name.to_string(), is_dir: false, size: content.len() as u64, modified_secs: tick, modified_nanos: 0 }
}

impl State {
    fn has_dir(&self, sub: Option<&str>) -> bool {
        sub.is_none_or(|s| self.dirs.contains(s))
    }

    fn put(&mut self, k: Key, bytes: Vec<u8>) -> io::Result<()> {
        if !self.has_dir((!k.0.is_empty()).then_some(k.0.as_str())) {
            return Err(missing(&k.0));
        }
        self.tick += 1;
        self.files.insert(k, (bytes, self.tick));
        Ok(())
    }
}

impl Dir for MemDir {
    fn list(&self, sub: Option<&str>) -> io::Result<Vec<DirEntry>> {
        if let Some(s) = sub {
            check_name(s)?;
        }
        let st = self.lock();
        if !st.has_dir(sub) {
            return Err(missing("folder"));
        }
        let want = sub.unwrap_or("");
        let mut out: Vec<DirEntry> = st.files.iter().filter(|((s, _), _)| s == want).map(|((_, n), (c, t))| file_entry(n, c, *t)).collect();
        if sub.is_none() {
            out.extend(st.dirs.iter().map(|d| DirEntry { name: d.clone(), is_dir: true, size: 0, modified_secs: 0, modified_nanos: 0 }));
        }
        Ok(out)
    }

    fn stat(&self, sub: Option<&str>, name: &str) -> io::Result<Option<DirEntry>> {
        let k = key(sub, name)?;
        Ok(self.lock().files.get(&k).map(|(c, t)| file_entry(name, c, *t)))
    }

    fn read(&self, sub: Option<&str>, name: &str) -> io::Result<Vec<u8>> {
        let k = key(sub, name)?;
        self.lock().files.get(&k).map(|(c, _)| c.clone()).ok_or_else(|| missing(name))
    }

    fn write(&self, sub: Option<&str>, name: &str, bytes: &[u8]) -> io::Result<()> {
        let k = key(sub, name)?;
        self.lock().put(k, bytes.to_vec())
    }

    fn rename(&self, from_sub: Option<&str>, from: &str, to_sub: Option<&str>, to: &str) -> io::Result<()> {
        let (a, b) = (key(from_sub, from)?, key(to_sub, to)?);
        let mut st = self.lock();
        let (content, _) = st.files.get(&a).cloned().ok_or_else(|| missing(from))?;
        st.put(b.clone(), content)?;
        if a != b {
            st.files.remove(&a);
        }
        Ok(())
    }

    fn copy(&self, from_sub: Option<&str>, from: &str, to_sub: Option<&str>, to: &str) -> io::Result<()> {
        let (a, b) = (key(from_sub, from)?, key(to_sub, to)?);
        let mut st = self.lock();
        let (content, _) = st.files.get(&a).cloned().ok_or_else(|| missing(from))?;
        st.put(b, content)
    }

    fn remove(&self, sub: Option<&str>, name: &str) -> io::Result<()> {
        let k = key(sub, name)?;
        self.lock().files.remove(&k).map(|_| ()).ok_or_else(|| missing(name))
    }

    fn create_dir(&self, sub: &str) -> io::Result<()> {
        check_name(sub)?;
        self.lock().dirs.insert(sub.to_string());
        Ok(())
    }
}
