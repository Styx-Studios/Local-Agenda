//! Reminders on Linux: a desktop notification over D-Bus (`org.freedesktop.Notifications`) at the
//! reminder's time, raised by the agent (Linux has no scheduled notifications to hand them to). A
//! ringing reminder is critical (stays until answered on most desktops) and asks for the alarm
//! sound by its freedesktop name; Snooze and Dismiss are notification actions.

use std::sync::mpsc::Sender;

use notify_rust::{Hint, Notification, Timeout, Urgency};

use super::plan::Alarm;

/// The labels of the notification's buttons, in the user's language.
pub struct Buttons {
    pub snooze: String,
    pub dismiss: String,
}

/// Shows `alarm`. When the user picks Snooze, `snoozed` gets the alarm back (the agent fires it
/// again later).
pub fn show(alarm: &Alarm, title: &str, body: &str, buttons: &Buttons, snoozed: Sender<Alarm>) -> Result<(), String> {
    if cfg!(test) {
        return Err("not in tests".into());
    }
    let mut n = Notification::new();
    n.appname("Local Agenda").summary(title).body(body).icon(crate::APP_ID);
    n.hint(Hint::DesktopEntry(crate::APP_ID.to_string()));
    n.action("snooze", &buttons.snooze).action("dismiss", &buttons.dismiss);
    if alarm.ring {
        n.urgency(Urgency::Critical).timeout(Timeout::Never).hint(Hint::SoundName("alarm-clock-elapsed".into()));
    } else {
        n.urgency(Urgency::Normal).hint(Hint::SoundName("message-new-instant".into()));
    }
    let handle = n.show().map_err(|e| e.to_string())?;
    let alarm = alarm.clone();
    // Waiting for the answer blocks: one short thread per shown reminder.
    let spawned = std::thread::Builder::new().name("reminder-answer".into()).spawn(move || {
        handle.wait_for_action(|action| {
            if action == "snooze" {
                let _ = snoozed.send(alarm);
            }
        });
    });
    spawned.map(|_| ()).map_err(|e| e.to_string())
}
