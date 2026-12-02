# Local Agenda roadmap

The honest state of the app: what exists, what is missing and what is planned. Each phase ends in a
release; release notes list what changed.

## Phase 1: core and CLI/MCP (released in 0.1.0)

- Core library: events, tasks and calendars as folders of `.ics` files (one item per file, plus
  `calendar.json`), tolerant reading, careful writes, conflict copies from Syncthing, OneDrive and
  Drive, trash, agent origin, recurrence, local index, `.ics` import and export.
- `localagenda-cli` with `list`, `add`, `import`, `export`, `conflicts` and an MCP server over stdio.
- Signed CLI binaries for Windows, Linux x86_64 and static Linux ARM64.
- The desktop window is only a placeholder.

## Phase 2: Android (released in 0.2.0)

Compose interface on the same Rust core (through UniFFI), calendar folders picked with the system
file picker, one calendar at a time in a side panel, month/week/day/list/tasks views, alarms that
survive Doze, reboots and time-zone changes, and a "reminder health" screen (exact alarms,
notifications, battery, full-screen, Do Not Disturb, and the Xiaomi auto-start setting).

## Phase 3: desktop (Windows, Linux)

Month, week, day, list and tasks views in egui; drag to create, move and resize; the same calendar
side panel as Android.

## Phase 4: desktop reminders

A background mode (`--agent`) in the tray: native notifications on Windows and Linux, autostart and
a systemd user service.

## Phase 5: extras

Read-only mirror into the Android system calendar (opt-in), automations (weekly summary, daily
summary, recurring tasks, overdue reminder), notes with tags, `.ics` subscription by link, BYOK AI.

## Known gaps today

- No desktop calendar window yet.
- Android: no in-app updater yet (install new versions from the release page); tasks have no reminders;
  a reminder rings as an alarm per calendar (a switch on the phone), not per reminder; editing one
  occurrence of a recurring event changes the whole series.
- Android on Xiaomi/HyperOS: turn on "Autostart" and battery "No restrictions" from the app's
  Reminder health screen, or reminders may not arrive.
- Edited single occurrences of a recurring event (`RECURRENCE-ID` overrides) are kept in the file but not
  applied when listing: the list shows the series as the main event says (a moved or cancelled occurrence
  still shows at its old time, and free slots trust that).
- Time zones are read by IANA name only (`America/Sao_Paulo`). Windows names from Outlook invitations
  (`E. South America Standard Time`) and the file's own `VTIMEZONE` are not used yet: such times are read in
  your zone.
- Rules that repeat every second or minute are refused, and a rule is followed for 100 years after its
  first date.
- The CLI knows your time zone only from the `TZ` variable (UTC when unset), also on Windows.
- No translations of the CLI: its messages are in English.
- The app icon is a placeholder.
