//! Calendars subscribed by link: a read-only folder whose items are replaced by an `.ics` the app
//! downloads. The core never touches the network: the app fetches the text (desktop and Android
//! each with their own HTTPS client) and hands it to [`Calendar::apply_subscription`].
//!
//! Rules: the link is `https://` only (`webcal://` is rewritten, `http://` refused); the text is
//! at most [`MAX_ICS_BYTES`] and must be an iCalendar file, or nothing is touched (the last good
//! copy stays); each item is written by temporary file plus rename, and only when it changed;
//! items that left the feed are removed (a subscription is a mirror, not the user's data). When
//! it was last refreshed, and why the last try failed, live in a hidden status file next to the
//! items, so every device that sees the folder can say so.

use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::dir::{Dir, FsDir};
use crate::folder::item_name;
use crate::ics::{self, Component};
use crate::names::{Kind, classify, file_name_for};
use crate::portable::split_ics;
use crate::{Calendar, CalendarInfo, Error, Result, Subscription, ids};

/// The largest `.ics` the app reads (a download, an import or a file shared to it).
pub const MAX_ICS_BYTES: usize = 8 * 1024 * 1024;
/// How often a subscription is fetched when the user does not say: every 6 hours.
pub const DEFAULT_REFRESH_MINUTES: u32 = 6 * 60;
/// The shortest and longest refresh intervals the core accepts.
pub const MIN_REFRESH_MINUTES: u32 = 15;
pub const MAX_REFRESH_MINUTES: u32 = 7 * 24 * 60;
/// After a failed try, the next one waits at least this long (or the interval, when shorter).
const RETRY_MINUTES: u32 = 30;
/// The hidden file with the refresh status (a dotfile: never read as an item).
pub const STATUS_FILE: &str = ".subscription.json";

/// What the last refreshes did. Times are Unix seconds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubscriptionStatus {
    /// When the items were last replaced by a good download.
    #[serde(default)]
    pub last_success: Option<i64>,
    /// When a refresh was last tried, good or not.
    #[serde(default)]
    pub last_attempt: Option<i64>,
    /// Why the last try failed; `None` after a good one.
    #[serde(default)]
    pub last_error: Option<String>,
}

/// What one refresh changed in the folder.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefreshReport {
    /// Item files created or rewritten.
    pub written: Vec<String>,
    /// Item files removed because their item left the feed.
    pub removed: Vec<String>,
    /// Items already as the feed has them (not rewritten).
    pub unchanged: usize,
    pub warnings: Vec<String>,
}

/// A refresh interval inside the accepted range.
pub fn clamp_refresh(minutes: u32) -> u32 {
    minutes.clamp(MIN_REFRESH_MINUTES, MAX_REFRESH_MINUTES)
}

/// The link a subscription fetches: `https://` only. `webcal://` and `webcals://` (how calendar
/// sites publish) become `https://`; `http://`, other schemes, credentials in the link, spaces
/// and a missing host are refused.
pub fn subscription_url(input: &str) -> Result<String> {
    let trimmed = input.trim();
    let lower = trimmed.to_ascii_lowercase();
    let rest =
        ["https://", "webcal://", "webcals://"].iter().find(|scheme| lower.starts_with(*scheme)).map(|scheme| &trimmed[scheme.len()..]).ok_or_else(
            || {
                if lower.starts_with("http://") {
                    Error::Invalid("the link must use https:// (plain http:// is refused: anyone on the way could read or change it)".into())
                } else {
                    Error::Invalid(format!("`{trimmed}` is not an https:// or webcal:// link"))
                }
            },
        )?;
    if rest.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(Error::Invalid("the link has spaces or control characters".into()));
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') {
        return Err(Error::Invalid("the link carries a user name or password: remove it".into()));
    }
    let host = authority.rsplit_once(':').map_or(authority, |(h, _)| h);
    if host.is_empty() {
        return Err(Error::Invalid("the link has no host".into()));
    }
    Ok(format!("https://{rest}"))
}

impl Calendar {
    /// Make a disk folder a subscribed calendar (created if needed); its items arrive with the
    /// first [`Calendar::apply_subscription`].
    pub fn create_subscription(dir: &Path, name: &str, color: Option<&str>, url: &str, refresh_minutes: u32) -> Result<Calendar> {
        Calendar::create_subscription_in(Arc::new(FsDir::create(dir)?), &dir.display().to_string(), name, color, url, refresh_minutes)
    }

    /// [`Calendar::create_subscription`] over any [`Dir`]. The folder must hold no items yet: a
    /// refresh replaces everything in it.
    pub fn create_subscription_in(
        dir: Arc<dyn Dir>,
        label: &str,
        name: &str,
        color: Option<&str>,
        url: &str,
        refresh_minutes: u32,
    ) -> Result<Calendar> {
        let url = subscription_url(url)?;
        if name.trim().is_empty() {
            return Err(Error::Invalid("the calendar needs a name".into()));
        }
        let listing = dir.list(None).map_err(|e| Error::io(Path::new(label), e))?;
        if listing.iter().any(|e| !e.is_dir && classify(&e.name) == Kind::Item) {
            return Err(Error::Refused("this folder already holds events or tasks: a subscription needs an empty folder".into()));
        }
        let info = CalendarInfo {
            id: ids::new_id(),
            name: name.trim().to_string(),
            color: color.map(str::to_string),
            read_only: true,
            subscription: Some(Subscription { url, refresh_minutes: clamp_refresh(refresh_minutes) }),
        };
        let cal = Calendar { dir, label: label.to_string(), info };
        cal.save_info()?;
        Ok(cal)
    }

    /// The refresh status; empty for a calendar never refreshed (or not a subscription).
    pub fn subscription_status(&self) -> SubscriptionStatus {
        self.dir.read(None, STATUS_FILE).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Whether a subscription should be fetched at `now` (Unix seconds): never refreshed, or its
    /// interval passed since the last good refresh. After a failure it waits a little before
    /// trying again. Always false for a calendar that is not a subscription.
    pub fn refresh_due(&self, now: i64) -> bool {
        let Some(sub) = &self.info.subscription else { return false };
        let status = self.subscription_status();
        let every = i64::from(clamp_refresh(sub.refresh_minutes)) * 60;
        let retry = i64::from(RETRY_MINUTES.min(sub.refresh_minutes)) * 60;
        let stale = status.last_success.is_none_or(|t| now.saturating_sub(t) >= every || t > now);
        let rested = status.last_attempt.is_none_or(|t| now.saturating_sub(t) >= retry || t > now);
        stale && rested
    }

    /// Replace the items with those of a downloaded `.ics` (one file per `UID`), then note the
    /// success. Text that is too big or holds no calendar is refused before anything is written.
    pub fn apply_subscription(&self, text: &str, now: i64) -> Result<RefreshReport> {
        if self.info.subscription.is_none() {
            return Err(Error::Invalid(format!("calendar `{}` is not a subscription", self.info.name)));
        }
        if text.len() > MAX_ICS_BYTES {
            return Err(Error::Invalid(format!("the calendar is larger than {} MiB", MAX_ICS_BYTES / (1024 * 1024))));
        }
        if !text.to_ascii_uppercase().contains("BEGIN:VCALENDAR") {
            return Err(Error::Invalid("the link did not give a calendar (.ics) file".into()));
        }
        let (docs, warnings) = split_ics(text, None);
        let mut report = RefreshReport { warnings, ..RefreshReport::default() };
        let names = file_names(&docs);
        for ((_, root), name) in docs.iter().zip(&names) {
            let name = item_name(name)?;
            let same = self.dir.read(None, name).ok().is_some_and(|old| same_ignoring_stamps(&old, root));
            if same {
                report.unchanged += 1;
            } else {
                self.put(None, name, ics::to_string(root).as_bytes())?;
                report.written.push(name.to_string());
            }
        }
        let keep: HashSet<&str> = names.iter().map(String::as_str).collect();
        let listing = self.dir.list(None).map_err(|e| self.err(None, "", e))?;
        for entry in listing.iter().filter(|e| !e.is_dir && classify(&e.name) == Kind::Item && !keep.contains(e.name.as_str())) {
            self.dir.remove(None, &entry.name).map_err(|e| self.err(None, &entry.name, e))?;
            report.removed.push(entry.name.clone());
        }
        report.removed.sort();
        self.write_status(&SubscriptionStatus { last_success: Some(now), last_attempt: Some(now), last_error: None })?;
        Ok(report)
    }

    /// Note a failed refresh: the items stay as they were, the status says why.
    pub fn subscription_failed(&self, why: &str, now: i64) -> Result<()> {
        let mut status = self.subscription_status();
        status.last_attempt = Some(now);
        status.last_error = Some(why.chars().take(500).collect());
        self.write_status(&status)
    }

    fn write_status(&self, status: &SubscriptionStatus) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(status).map_err(|e| Error::Invalid(e.to_string()))?;
        self.put(None, STATUS_FILE, &bytes)
    }
}

/// A file name per document, stable across refreshes (from the `UID`); two `UID`s that clean to
/// the same name get `-2`, `-3`, ... in `UID` order.
fn file_names(docs: &[(String, Component)]) -> Vec<String> {
    let mut order: Vec<usize> = (0..docs.len()).collect();
    order.sort_by(|a, b| docs[*a].0.cmp(&docs[*b].0));
    let mut taken: HashSet<String> = HashSet::new();
    let mut names = vec![String::new(); docs.len()];
    for i in order {
        let first = file_name_for(&docs[i].0);
        let stem = first.trim_end_matches(".ics").to_string();
        let mut name = first;
        let mut n = 2;
        while taken.contains(&name.to_ascii_lowercase()) {
            name = format!("{stem}-{n}.ics");
            n += 1;
        }
        taken.insert(name.to_ascii_lowercase());
        names[i] = name;
    }
    names
}

/// Whether the file on disk already says what `root` says, apart from `DTSTAMP` (many servers
/// stamp every item with the time of the download, which would rewrite every file every time).
fn same_ignoring_stamps(old: &[u8], root: &Component) -> bool {
    let (top, _) = ics::parse(&String::from_utf8_lossy(old));
    let Some(old_root) = top.into_iter().find(|c| c.name == "VCALENDAR") else { return false };
    without_stamps(old_root) == without_stamps(root.clone())
}

fn without_stamps(mut c: Component) -> Component {
    c.remove("DTSTAMP");
    c.children = c.children.into_iter().map(without_stamps).collect();
    c
}
