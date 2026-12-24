//! Helpers shared by the unit tests and the kittest suite.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Everything one test makes is under one folder of its thread, `%TEMP%/localagenda-test-<process>-<n>`, which goes
/// with the thread, also when the test fails. (With `--test-threads=1` all of them run in the main thread, whose
/// folder may stay.)
struct Root(PathBuf);

impl Drop for Root {
    fn drop(&mut self) {
        // A thread of the app may still be closing a file.
        for _ in 0..40 {
            match std::fs::remove_dir_all(&self.0) {
                Ok(()) => return,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(25)),
            }
        }
        eprintln!("left behind: {}", self.0.display());
    }
}

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn next() -> usize {
    NEXT.fetch_add(1, Ordering::Relaxed)
}

thread_local! {
    static ROOT: Root = Root(std::env::temp_dir().join(format!("localagenda-test-{}-{}", std::process::id(), next())));
}

/// The folder of this test: the same at each call. Not made yet.
pub fn root() -> PathBuf {
    ROOT.with(|root| root.0.clone())
}

/// An empty scratch folder no other call gets.
pub fn tempdir(name: &str) -> PathBuf {
    let dir = root().join(format!("{name}-{}", next()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// One `.ics` file with a single event (`start` and `end` as iCalendar local times, floating).
pub fn write_event(dir: &Path, uid: &str, title: &str, start: &str, end: &str) {
    let text = format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261201T000000Z\r\nDTSTART:{start}\r\nDTEND:{end}\r\nSUMMARY:{title}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    );
    std::fs::write(dir.join(format!("{uid}.ics")), text).unwrap();
}

/// One `.ics` file with a single task due on `due` (`YYYYMMDD`).
pub fn write_task(dir: &Path, uid: &str, title: &str, due: &str) {
    let text = format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//EN\r\nBEGIN:VTODO\r\nUID:{uid}\r\nDTSTAMP:20261201T000000Z\r\nDUE;VALUE=DATE:{due}\r\nSUMMARY:{title}\r\nEND:VTODO\r\nEND:VCALENDAR\r\n"
    );
    std::fs::write(dir.join(format!("{uid}.ics")), text).unwrap();
}

#[test]
fn what_a_test_makes_goes_with_it() {
    let made = std::thread::spawn(|| {
        std::fs::write(tempdir("gone").join("a.txt"), b"x").unwrap();
        assert!(root().exists());
        std::panic::catch_unwind(|| panic!("a test that fails")).unwrap_err();
        root()
    });
    let left = made.join().unwrap();
    assert!(!left.exists(), "{}", left.display());
}
