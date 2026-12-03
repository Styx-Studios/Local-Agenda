mod common;

use common::{ics, read, write};
use localagenda_core::subscribe::{DEFAULT_REFRESH_MINUTES, MAX_ICS_BYTES, STATUS_FILE, subscription_url};
use localagenda_core::{Calendar, Error, Event, Item, When, Zone};

const NOW: i64 = 1_796_000_000;

fn vevent(uid: &str, title: &str, stamp: &str) -> String {
    format!("BEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:{stamp}\r\nDTSTART:20261203T140000Z\r\nDTEND:20261203T150000Z\r\nSUMMARY:{title}\r\nEND:VEVENT\r\n")
}

fn feed(events: &[(&str, &str)], stamp: &str) -> String {
    ics(&events.iter().map(|(u, t)| vevent(u, t, stamp)).collect::<String>())
}

fn subscribed(dir: &std::path::Path) -> Calendar {
    Calendar::create_subscription(dir, "Holidays", Some("#aa3344"), "webcal://example.org/holidays.ics", DEFAULT_REFRESH_MINUTES).expect("subscribe")
}

fn titles(cal: &Calendar) -> Vec<String> {
    let mut t: Vec<String> = cal.load(None).expect("load").items.iter().map(|i| i.title().to_string()).collect();
    t.sort();
    t
}

#[test]
fn links_are_https_only() {
    assert_eq!(subscription_url(" webcal://example.org/a.ics ").expect("webcal"), "https://example.org/a.ics");
    assert_eq!(subscription_url("WEBCALS://example.org/a.ics").expect("webcals"), "https://example.org/a.ics");
    assert_eq!(subscription_url("https://example.org:8443/a?x=1").expect("https"), "https://example.org:8443/a?x=1");
    for bad in [
        "http://example.org/a.ics",
        "ftp://example.org/a.ics",
        "example.org/a.ics",
        "https://",
        "https://user:pw@example.org/a",
        "https://exa mple.org/",
    ] {
        assert!(matches!(subscription_url(bad), Err(Error::Invalid(_))), "{bad} should be refused");
    }
}

#[test]
fn a_subscription_is_read_only_and_remembers_its_link() {
    let tmp = tempfile::tempdir().expect("tmp");
    let mut cal = subscribed(tmp.path());
    let cal2 = Calendar::open(tmp.path()).expect("reopen");
    let sub = cal2.info().subscription.clone().expect("a subscription");
    assert_eq!(sub.url, "https://example.org/holidays.ics");
    assert_eq!(sub.refresh_minutes, 6 * 60);
    assert!(cal2.info().read_only);
    let new = Event::new("n", "Mine", When::parse_input("2026-12-02T12:00", Zone::UTC).expect("time"));
    assert!(matches!(cal2.save(&Item::Event(new)), Err(Error::Refused(m)) if m.contains("subscription")));
    assert!(matches!(cal.set_read_only(false), Err(Error::Refused(_))), "a subscription cannot be made writable");
}

#[test]
fn a_folder_with_items_cannot_become_a_subscription() {
    let tmp = tempfile::tempdir().expect("tmp");
    write(tmp.path(), "mine.ics", &common::event_ics("mine", ""));
    let r = Calendar::create_subscription(tmp.path(), "X", None, "https://example.org/x.ics", 60);
    assert!(matches!(r, Err(Error::Refused(_))));
    assert!(tmp.path().join("mine.ics").exists());
}

#[test]
fn a_refresh_splits_the_feed_into_one_file_per_uid() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = subscribed(tmp.path());
    // A repeating event with an override shares its UID: it stays one file.
    let text = ics(&format!(
        "{}{}BEGIN:VEVENT\r\nUID:r\r\nDTSTAMP:20261201T000000Z\r\nRECURRENCE-ID:20261210T140000Z\r\nDTSTART:20261210T160000Z\r\nSUMMARY:Moved\r\nEND:VEVENT\r\n",
        vevent("a@example.org", "Alpha", "20261201T000000Z"),
        vevent("r", "Weekly", "20261201T000000Z").replace("SUMMARY:Weekly", "SUMMARY:Weekly\r\nRRULE:FREQ=WEEKLY"),
    ));
    let report = cal.apply_subscription(&text, NOW).expect("refresh");
    assert_eq!(report.written.len(), 2);
    assert!(tmp.path().join("a@example.org.ics").exists() && tmp.path().join("r.ics").exists());
    assert!(read(tmp.path(), "r.ics").contains("RECURRENCE-ID"));
    assert_eq!(titles(&cal), ["Alpha", "Weekly"]);
    let status = cal.subscription_status();
    assert_eq!((status.last_success, status.last_attempt, status.last_error), (Some(NOW), Some(NOW), None));
}

#[test]
fn a_refresh_replaces_changes_and_removes_and_leaves_the_rest_alone() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = subscribed(tmp.path());
    cal.apply_subscription(&feed(&[("a", "Alpha"), ("b", "Beta"), ("c", "Gamma")], "20261201T000000Z"), NOW).expect("first");
    let untouched = std::fs::metadata(tmp.path().join("a.ics")).expect("meta").modified().expect("mtime");
    std::thread::sleep(std::time::Duration::from_millis(20));
    // A new DTSTAMP everywhere (servers stamp the download time), Beta renamed, Gamma gone, Delta new.
    let report = cal.apply_subscription(&feed(&[("a", "Alpha"), ("b", "Beta 2"), ("d", "Delta")], "20261202T000000Z"), NOW + 60).expect("second");
    assert_eq!(report.unchanged, 1, "only DTSTAMP changed for Alpha: not rewritten");
    assert_eq!(report.written, ["b.ics", "d.ics"]);
    assert_eq!(report.removed, ["c.ics"]);
    assert_eq!(std::fs::metadata(tmp.path().join("a.ics")).expect("meta").modified().expect("mtime"), untouched);
    assert_eq!(titles(&cal), ["Alpha", "Beta 2", "Delta"]);
    assert!(!tmp.path().join(".lixeira").exists(), "a mirror does not fill the trash");
    // calendar.json and the status file are not items: they stay.
    assert!(tmp.path().join("calendar.json").exists() && tmp.path().join(STATUS_FILE).exists());
}

#[test]
fn a_failed_refresh_keeps_the_last_good_copy() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = subscribed(tmp.path());
    cal.apply_subscription(&feed(&[("a", "Alpha")], "20261201T000000Z"), NOW).expect("first");
    // A captive portal's HTML page, or an empty answer: refused before anything is touched.
    for bad in ["<html><body>Sign in to the Wi-Fi</body></html>", ""] {
        assert!(matches!(cal.apply_subscription(bad, NOW + 60), Err(Error::Invalid(_))));
    }
    cal.subscription_failed("example.org answered HTTP 503", NOW + 60).expect("note the failure");
    assert_eq!(titles(&cal), ["Alpha"]);
    let status = Calendar::open(tmp.path()).expect("reopen").subscription_status();
    assert_eq!(status.last_success, Some(NOW), "when it was last updated is still known");
    assert_eq!(status.last_attempt, Some(NOW + 60));
    assert_eq!(status.last_error.as_deref(), Some("example.org answered HTTP 503"));
}

#[test]
fn an_oversized_feed_is_refused() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = subscribed(tmp.path());
    cal.apply_subscription(&feed(&[("a", "Alpha")], "20261201T000000Z"), NOW).expect("first");
    let mut big = feed(&[("b", "Beta")], "20261201T000000Z");
    big.push_str(&"X".repeat(MAX_ICS_BYTES));
    assert!(matches!(cal.apply_subscription(&big, NOW + 60), Err(Error::Invalid(m)) if m.contains("MiB")));
    assert_eq!(titles(&cal), ["Alpha"]);
}

#[test]
fn uids_that_clean_to_the_same_name_get_their_own_files() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = subscribed(tmp.path());
    cal.apply_subscription(&feed(&[("a b", "One"), ("a/b", "Two"), ("A_B", "Three")], "20261201T000000Z"), NOW).expect("refresh");
    assert_eq!(titles(&cal), ["One", "Three", "Two"]);
    // The names are stable: the same feed again writes nothing.
    let again = cal.apply_subscription(&feed(&[("a b", "One"), ("a/b", "Two"), ("A_B", "Three")], "20261201T000000Z"), NOW + 1).expect("again");
    assert!(again.written.is_empty() && again.removed.is_empty() && again.unchanged == 3, "{again:?}");
}

#[test]
fn refreshing_is_due_after_the_interval_and_waits_after_a_failure() {
    let tmp = tempfile::tempdir().expect("tmp");
    let cal = subscribed(tmp.path());
    assert!(cal.refresh_due(NOW), "never refreshed");
    cal.apply_subscription(&feed(&[("a", "Alpha")], "20261201T000000Z"), NOW).expect("refresh");
    assert!(!cal.refresh_due(NOW + 60));
    assert!(cal.refresh_due(NOW + 6 * 3600));
    cal.subscription_failed("offline", NOW + 6 * 3600).expect("fail");
    assert!(!cal.refresh_due(NOW + 6 * 3600 + 60), "a failure is not retried at once");
    assert!(cal.refresh_due(NOW + 6 * 3600 + 30 * 60));
    // A calendar that is not a subscription is never due, and cannot be refreshed.
    let other = tempfile::tempdir().expect("tmp");
    let plain = common::calendar(other.path());
    assert!(!plain.refresh_due(NOW));
    assert!(plain.apply_subscription(&feed(&[("a", "Alpha")], "20261201T000000Z"), NOW).is_err());
}
