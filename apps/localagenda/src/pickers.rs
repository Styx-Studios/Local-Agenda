//! The native file picker, off the UI thread.
//!
//! A synchronous `rfd::FileDialog` on the UI thread re-enters winit's event handler on Windows and
//! can abort the app, so the mold is local-pdf's: `rfd::AsyncFileDialog` driven by `pollster` on a
//! worker thread, one picker at a time, the answer drained on the next frame (like
//! `updater.tick`). rfd 0.17 keeps its default backends: the native dialog on Windows, the XDG
//! portal through zbus (pure Rust) on Linux, a Zenity fallback when there is no portal.
//!
//! Opening a picker never blocks the frame, and a cancelled dialog is silence.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

/// A choice, ready to be consumed on a later frame.
pub enum Picked {
    /// A folder chosen in [`Pickers::ask_folder`].
    Folder(PathBuf),
}

/// The picker in flight, plus the choices waiting for the frame that consumes them.
#[derive(Default)]
pub struct Pickers {
    /// Shared with the thread of the open dialog, and with nobody else: a thread that never started, or broke down,
    /// has let go of it too.
    showing: Arc<()>,
    done: Arc<Mutex<Vec<Picked>>>,
}

/// The native dialog, to run on a thread of its own.
#[cfg(not(test))]
fn folder_dialog(title: &str, start: Option<&str>) -> impl FnOnce() -> Option<Picked> + Send + use<> {
    let mut dialog = rfd::AsyncFileDialog::new().set_title(title);
    if let Some(dir) = start.filter(|s| !s.is_empty()) {
        dialog = dialog.set_directory(dir);
    }
    move || pollster::block_on(dialog.pick_folder()).map(|handle| Picked::Folder(handle.path().to_path_buf()))
}

/// A test opens no dialog on the person's screen: it reads as one that was cancelled at once.
#[cfg(test)]
fn folder_dialog(_: &str, _: Option<&str>) -> impl FnOnce() -> Option<Picked> + Send + use<> {
    || None
}

impl Pickers {
    /// Whether a picker is open.
    pub fn busy(&self) -> bool {
        Arc::strong_count(&self.showing) > 1
    }

    /// Whether a picker is open, or its answer still waits for the next frame.
    pub fn pending(&self) -> bool {
        // In this order: the thread leaves the answer before it lets go.
        self.busy() || !self.done.lock().unwrap_or_else(PoisonError::into_inner).is_empty()
    }

    /// A dialog that stays open until the test answers it.
    #[cfg(test)]
    pub fn held_open(&self) -> std::sync::mpsc::Sender<PathBuf> {
        let (answer, answered) = std::sync::mpsc::channel();
        assert!(self.run(&egui::Context::default(), move || answered.recv().ok().map(Picked::Folder)));
        answer
    }

    /// Asks for one folder. `start` is the directory the dialog opens in.
    pub fn ask_folder(&self, ctx: &egui::Context, title: &str, start: Option<&str>) -> bool {
        self.run(ctx, folder_dialog(title, start))
    }

    /// Runs `dialog` on a worker thread; its result is queued, and the frame that asked is woken up.
    fn run(&self, ctx: &egui::Context, dialog: impl FnOnce() -> Option<Picked> + Send + 'static) -> bool {
        if self.busy() {
            return false;
        }
        let showing = self.showing.clone();
        let done = self.done.clone();
        let ctx = ctx.clone(); // an Arc inside: cheap; the thread needs 'static
        std::thread::Builder::new()
            .name("file-picker".into())
            .spawn(move || {
                if let Some(picked) = dialog() {
                    done.lock().unwrap_or_else(PoisonError::into_inner).push(picked);
                }
                drop(showing);
                ctx.request_repaint(); // wakes the frame that consumes the answer
            })
            .is_ok()
    }

    /// The choices ready so far; the frame that asks clears the queue.
    pub fn take(&self) -> Vec<Picked> {
        std::mem::take(&mut *self.done.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Busy" that never ends would keep the folder buttons off, and an update waiting, until the app closes.
    #[test]
    fn a_dialog_that_broke_down_is_not_open_for_ever() {
        let pickers = Pickers::default();
        assert!(pickers.run(&egui::Context::default(), || panic!("the native dialog broke down")));
        let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while pickers.busy() && std::time::Instant::now() < end {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!pickers.busy());
    }
}
