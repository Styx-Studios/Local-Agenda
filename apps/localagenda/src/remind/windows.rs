//! Reminders on Windows: scheduled toasts. Windows itself holds the next reminders and shows each
//! at its time, with the app (and the agent) closed; the agent and the window only keep that
//! schedule in step with the calendars ([`sync`]).
//!
//! An unpackaged app can raise toasts under its AppUserModelID once the ID is registered under
//! `HKCU\Software\Classes\AppUserModelId` with a display name and an icon ([`register`]); the MSI's
//! Start-menu shortcut is not needed for that.

use std::collections::HashSet;
use std::path::PathBuf;

use chrono::{DateTime, Duration, Utc};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::DateTime as WinDateTime;
use windows::UI::Notifications::{NotificationSetting, ScheduledToastNotification, ToastNotificationManager, ToastNotifier};
use windows::core::HSTRING;
use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

use super::plan::Alarm;
use super::toast;

/// The toasts' AppUserModelID: the app id, as the MSI and the Linux `.desktop` name it.
pub const AUMID: &str = crate::APP_ID;
/// A test reminder goes to its own group, so a sync never removes one.
const GROUP_TEST: &str = "test";

/// The group of the planned reminders: `plan`, or one of its own for a run with
/// `LOCALAGENDA_CONFIG_DIR` set (see [`toast::plan_group`]).
fn group_plan() -> String {
    toast::plan_group(std::env::var_os("LOCALAGENDA_CONFIG_DIR").as_deref())
}
/// Windows refuses a scheduled toast whose time has passed; one this close is left out.
const MIN_LEAD: Duration = Duration::seconds(5);

/// One reminder ready for the system: its toast XML and when to show it.
pub struct Ready {
    pub tag: String,
    pub at: DateTime<Utc>,
    pub xml: String,
}

impl Ready {
    /// The tag covers the content too: a renamed event replaces its toast instead of keeping the old text.
    pub fn new(alarm: &Alarm, xml: String) -> Ready {
        Ready { tag: toast::tag(&format!("{}\n{xml}", alarm.id)), at: alarm.at, xml }
    }
}

/// What a sync did, for the log and the reminders dialog.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Synced {
    pub added: usize,
    pub removed: usize,
    pub kept: usize,
}

/// Registers the AppUserModelID (display name and icon) so toasts show as "Local Agenda". Cheap and
/// idempotent: every start of the agent and of the window does it.
pub fn register(icon_png: &[u8]) -> Result<(), String> {
    if cfg!(test) {
        return Err("not in tests".into());
    }
    let icon = icon_path().ok_or("no LOCALAPPDATA")?;
    if let Some(dir) = icon.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    if std::fs::read(&icon).ok().as_deref() != Some(icon_png) {
        std::fs::write(&icon, icon_png).map_err(|e| e.to_string())?;
    }
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(format!(r"Software\Classes\AppUserModelId\{AUMID}")).map_err(|e| e.to_string())?;
    key.set_value("DisplayName", &"Local Agenda").map_err(|e| e.to_string())?;
    key.set_value("IconUri", &icon.to_string_lossy().into_owned()).map_err(|e| e.to_string())?;
    Ok(())
}

fn icon_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(|d| PathBuf::from(d).join("LocalAgenda").join("notification-icon.png"))
}

/// The way to the toasts: [`sync`], [`schedule_test`] and [`allowed`] all start here.
fn notifier() -> Result<ToastNotifier, String> {
    if cfg!(test) {
        return Err("not in tests".into());
    }
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID)).map_err(|e| e.to_string())
}

/// Whether Windows lets the app show notifications (the user can turn them off per app).
pub fn allowed() -> bool {
    notifier().and_then(|n| n.Setting().map_err(|e| e.to_string())).map(|s| s == NotificationSetting::Enabled).unwrap_or(false)
}

fn win_time(at: DateTime<Utc>) -> WinDateTime {
    // 100-nanosecond intervals since 1601-01-01.
    const EPOCH_DIFF_SECS: i64 = 11_644_473_600;
    WinDateTime { UniversalTime: (at.timestamp() + EPOCH_DIFF_SECS) * 10_000_000 + i64::from(at.timestamp_subsec_nanos() / 100) }
}

fn scheduled(ready: &Ready, group: &str) -> Result<ScheduledToastNotification, String> {
    let doc = XmlDocument::new().map_err(|e| e.to_string())?;
    doc.LoadXml(&HSTRING::from(ready.xml.as_str())).map_err(|e| e.to_string())?;
    let n = ScheduledToastNotification::CreateScheduledToastNotification(&doc, win_time(ready.at)).map_err(|e| e.to_string())?;
    n.SetTag(&HSTRING::from(ready.tag.as_str())).map_err(|e| e.to_string())?;
    n.SetGroup(&HSTRING::from(group)).map_err(|e| e.to_string())?;
    Ok(n)
}

/// Makes the system's schedule match `wanted`: removes planned toasts no longer wanted (an event
/// moved, renamed or deleted) and adds the missing ones. Toasts already in place are left alone.
pub fn sync(wanted: &[Ready], now: DateTime<Utc>) -> Result<Synced, String> {
    let notifier = notifier()?;
    let group = group_plan();
    let list = notifier.GetScheduledToastNotifications().map_err(|e| e.to_string())?;
    let wanted_tags: HashSet<&str> = wanted.iter().map(|r| r.tag.as_str()).collect();
    let mut have: HashSet<String> = HashSet::new();
    let mut out = Synced::default();
    for i in 0..list.Size().map_err(|e| e.to_string())? {
        let Ok(n) = list.GetAt(i) else { continue };
        if n.Group().map(|g| g.to_string()).unwrap_or_default() != group {
            continue;
        }
        let tag = n.Tag().map(|t| t.to_string()).unwrap_or_default();
        if wanted_tags.contains(tag.as_str()) && !have.contains(&tag) {
            have.insert(tag);
            out.kept += 1;
        } else {
            notifier.RemoveFromSchedule(&n).map_err(|e| e.to_string())?;
            out.removed += 1;
        }
    }
    for r in wanted {
        if have.contains(&r.tag) || r.at <= now + MIN_LEAD {
            continue;
        }
        notifier.AddToSchedule(&scheduled(r, &group)?).map_err(|e| e.to_string())?;
        have.insert(r.tag.clone());
        out.added += 1;
    }
    Ok(out)
}

/// A test reminder (from the reminders dialog) at `ready.at`; never touched by [`sync`].
pub fn schedule_test(ready: &Ready) -> Result<(), String> {
    notifier()?.AddToSchedule(&scheduled(ready, GROUP_TEST)?).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_windows_clock_counts_from_1601_in_ticks() {
        let at = DateTime::from_timestamp(0, 0).unwrap();
        assert_eq!(win_time(at).UniversalTime, 116_444_736_000_000_000);
        let later = DateTime::from_timestamp(1, 500_000_000).unwrap();
        assert_eq!(win_time(later).UniversalTime - win_time(at).UniversalTime, 15_000_000);
    }
}
