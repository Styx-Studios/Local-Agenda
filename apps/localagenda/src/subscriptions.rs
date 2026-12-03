//! Refreshing subscribed calendars on their own thread, so a slow server never holds up the
//! window or the calendar thread. The store asks every minute which calendars are due (a quick
//! read of `calendar.json` and the status file); only a due subscription is fetched. The result
//! lands in the folder (the core writes it) and the calendar is read again for the window.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use localagenda_core::{Calendar, RefreshReport};

use crate::worker::{self, Reply};

/// Downloads a link's text: [`crate::fetch::fetch`] in the app, a fixture in tests.
pub type Fetcher = Arc<dyn Fn(&str) -> Result<String, String> + Send + Sync>;

/// One request to the thread: look at these calendars; `force` refreshes them even when not due
/// ("Refresh now"), and reports a failure on the status line.
pub struct Job {
    pub paths: Vec<PathBuf>,
    pub force: bool,
}

/// Unix seconds now.
pub fn now_secs() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Refresh the calendar at `path` when it is a subscription that is due (or `force`). `None`:
/// nothing was done. A failed download or a refused file leaves the items as they were and notes
/// the failure in the folder.
pub fn refresh(path: &Path, now: i64, force: bool, fetch: &dyn Fn(&str) -> Result<String, String>) -> Option<Result<RefreshReport, String>> {
    let cal = Calendar::open(path).ok()?;
    let url = cal.info().subscription.as_ref()?.url.clone();
    if !force && !cal.refresh_due(now) {
        return None;
    }
    let result = fetch(&url).and_then(|text| cal.apply_subscription(&text, now).map_err(|e| e.to_string()));
    if let Err(why) = &result
        && let Err(e) = cal.subscription_failed(why, now)
    {
        log::warn!("the refresh status of {} was not written: {e}", path.display());
    }
    Some(result)
}

/// Starts the thread; it ends when the returned sender is dropped.
pub fn start(fetch: Fetcher, replies: Sender<Reply>, wake: impl Fn() + Send + 'static) -> Sender<Job> {
    let (tx, rx) = channel();
    let spawned = std::thread::Builder::new().name("subscriptions".into()).spawn(move || run(&rx, &replies, fetch.as_ref(), &wake));
    if let Err(e) = spawned {
        log::error!("cannot start the subscriptions thread: {e}");
    }
    tx
}

fn run(rx: &Receiver<Job>, replies: &Sender<Reply>, fetch: &dyn Fn(&str) -> Result<String, String>, wake: &dyn Fn()) {
    for job in rx {
        for path in job.paths {
            let Some(result) = refresh(&path, now_secs(), job.force, fetch) else { continue };
            let mut out = Vec::new();
            match result {
                Ok(report) => log::info!("{} refreshed: {} written, {} removed", path.display(), report.written.len(), report.removed.len()),
                Err(why) => {
                    log::info!("{} not refreshed: {why}", path.display());
                    if job.force {
                        out.push(Reply::Failed(why));
                    }
                }
            }
            out.push(Reply::Loaded(path.clone(), worker::read(&path)));
            if out.into_iter().any(|r| replies.send(r).is_err()) {
                return;
            }
            wake();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::tempdir;

    const NOW: i64 = 1_796_000_000;

    fn feed(title: &str) -> String {
        format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:h1\r\nDTSTART;VALUE=DATE:20261225\r\nSUMMARY:{title}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        )
    }

    fn subscribed(name: &str) -> PathBuf {
        let dir = tempdir(name);
        Calendar::create_subscription(&dir, "Holidays", None, "webcal://example.org/h.ics", 360).unwrap();
        dir
    }

    #[test]
    fn a_due_subscription_is_fetched_and_a_fresh_one_is_left_alone() {
        let dir = subscribed("sub-due");
        let calls = std::cell::Cell::new(0);
        let fetch = |url: &str| {
            calls.set(calls.get() + 1);
            assert_eq!(url, "https://example.org/h.ics", "webcal is fetched over https");
            Ok(feed("Christmas"))
        };
        assert!(refresh(&dir, NOW, false, &fetch).unwrap().is_ok());
        assert!(refresh(&dir, NOW + 60, false, &fetch).is_none(), "not due again yet");
        assert!(refresh(&dir, NOW + 60, true, &fetch).unwrap().is_ok(), "Refresh now");
        assert_eq!(calls.get(), 2);
        let items = Calendar::open(&dir).unwrap().load(None).unwrap().items;
        assert_eq!(items.len(), 1);
    }

    #[test]
    fn a_failed_download_keeps_the_last_good_copy() {
        let dir = subscribed("sub-fail");
        refresh(&dir, NOW, false, &|_: &str| Ok(feed("Christmas"))).unwrap().unwrap();
        let err = refresh(&dir, NOW + 7 * 3600, false, &|_: &str| Err("example.org answered HTTP 500".to_string())).unwrap().unwrap_err();
        assert!(err.contains("500"));
        let cal = Calendar::open(&dir).unwrap();
        assert_eq!(cal.load(None).unwrap().items[0].title(), "Christmas");
        let status = cal.subscription_status();
        assert_eq!(status.last_success, Some(NOW));
        assert_eq!(status.last_error.as_deref(), Some("example.org answered HTTP 500"));
    }

    #[test]
    fn a_plain_calendar_is_never_fetched() {
        let dir = tempdir("sub-plain");
        Calendar::create(&dir, "Mine", None).unwrap();
        assert!(refresh(&dir, NOW, true, &|_: &str| -> Result<String, String> { panic!("no network for a plain calendar") }).is_none());
    }

    #[test]
    fn the_thread_refreshes_and_sends_the_new_read() {
        let dir = subscribed("sub-thread");
        let (reply_tx, reply_rx) = channel();
        let jobs = start(Arc::new(|_: &str| Ok(feed("New year"))), reply_tx, || {});
        jobs.send(Job { paths: vec![dir.clone()], force: false }).unwrap();
        let reply = reply_rx.recv_timeout(std::time::Duration::from_secs(20)).unwrap();
        let Reply::Loaded(path, Ok(snapshot)) = reply else { panic!("expected a read") };
        assert_eq!(path, dir);
        assert_eq!(snapshot.loaded.items[0].title(), "New year");
        assert!(snapshot.status.as_ref().is_some_and(|s| s.last_success.is_some()));
    }
}
