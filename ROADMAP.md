# Local Agenda roadmap

The honest state of the app: what exists, what is missing and what is planned. Each phase ends in a
release; release notes list what changed.

## Phase 1: core and CLI/MCP (released in 0.1.0)

- Core library: events, tasks and calendars as folders of `.ics` files (one item per file, plus
  `calendar.json`), tolerant reading, careful writes, conflict copies from Syncthing, OneDrive and
  Drive, trash, agent origin, recurrence, local index, `.ics` import and export.
- `localagenda-cli` with `list`, `add`, `import`, `export`, `conflicts` and an MCP server over stdio.
- Signed CLI binaries for Windows, Linux x86_64 and static Linux ARM64.
- The desktop window was only a placeholder (phase 3 fills it).

## Phase 2: Android (released in 0.2.0; home-screen widget, task reminders and the in-app updater in 0.3.0)

Compose interface on the same Rust core (through UniFFI), calendar folders picked with the system
file picker, one calendar at a time in a side panel, month/week/day/list/tasks views, alarms that
survive Doze, reboots and time-zone changes, and a "reminder health" screen (exact alarms,
notifications, battery, full-screen, Do Not Disturb, and the Xiaomi auto-start setting). English, Brazilian Portuguese and Spanish (Spanish since 0.6.0).

## Phase 3: desktop (Windows, Linux; released in 0.4.1)

The egui window: the calendar side panel (folders you add or create, one calendar or all at a time,
rename and recolor), agenda, day, week and month views with keyboard shortcuts, event and task editors
(double-click a day or a time slot, or drag over a slot, to create; drag an event to move it, drag its
bottom edge to resize it), tasks grouped by due date, trash with undo (the button or Ctrl+Z), conflicts
side by side, English, Spanish and Brazilian Portuguese. Folders are read off the UI thread and re-read when the
window gets focus or a sync tool changes them; the window comes back at the size it was closed at. On Windows it draws
with DirectX 12, with OpenGL where there is no GPU for that, and else on the CPU; when no window can open, a message says
what was tried. An update waits while an editor or a form is open or a change is being written, and signing out of Windows
saves the preferences and the changes on their way. Still to come: editing one
occurrence of a repeating event, import and export from the window, Japanese.

The top bar ends with the suite's controls (since 0.6.0): search opens the command palette (also Ctrl+K), the AI
button opens the AI chat (phase 5),
the theme button cycles Automatic, Light and Dark, and the gear opens Settings (language, theme, week start, calendar
list, and the same "Run in the background" switch as File > Reminders, since 0.10.0).

## Phase 4: desktop reminders (released in 0.5.0)

File > Reminders turns on the background agent (`localagenda --agent`, started with the system), picks
which calendars ring as an alarm, lists the next reminders and sends a test in one minute.

- Windows: the next seven days of reminders become scheduled notifications, so Windows shows them
  with Local Agenda closed. Snooze and Dismiss are the system's own buttons; a ringing calendar uses
  the alarm style (looping sound, stays on screen). The agent re-plans when a sync app changes a calendar.
- Linux: the agent shows each reminder as a desktop notification (Snooze, Dismiss; critical and with
  the alarm sound for a ringing calendar) and starts from an XDG autostart entry.
- Both: the agent sits in the tray (a glyph drawn for each tray size, dark or light with the bar); a
  click opens the window and the menu stops the reminders. On Linux the icon is a StatusNotifierItem:
  KDE Plasma shows it, GNOME needs the AppIndicator extension, and without a tray the agent runs the same.
- Updates (since 0.10.0): the agent follows the installed program. When an update (the MSI, a package
  manager, the AppImage updater) replaces it, the agent starts the new one and quits within half a minute;
  the window, when it opens, also replaces an older agent, including one from 0.9 or earlier.

## Phase 5: extras

Three extras: the read-only mirror into the Android system calendar (opt-in), read-only calendars
with `.ics` subscription by link, and BYOK AI on the desktop.

- System calendar (Android, since 0.7.0): Settings > System calendar copies the calendars, one way, into the phone's
  calendar, so the calendar widget, the watch, Android Auto and other calendar apps show the events. The
  calendar permission is asked only then. Each calendar becomes a read-only system calendar with its name
  and color, under a "Local Agenda" account that talks to no server; a calendar can be left out. No
  reminders are copied: the app's own alarms stay the only ones. A repeating event goes in as its
  occurrences (60 days back to a year ahead, moved forward every 15 minutes), laid out by the same core
  as the app's views, so every calendar app shows exactly what Local Agenda shows. The copy follows every
  edit, every change a sync tool makes in a folder, and a calendar app's "refresh". Turning it off
  removes the account and everything it put there; so does uninstalling the app.
- Read-only calendars (since 0.8.0): `"read_only": true` in a calendar's `calendar.json` (Calendar settings on the
  desktop, the calendar's menu on Android). The core refuses every change to its items (save, move,
  delete, trash, conflicts, import); the window and the phone show a lock with the reason, and the CLI
  and MCP tools fail with a clear error. Keys of `calendar.json` the app does not know are kept.
- Subscription by link (since 0.8.0): an `https://` or `webcal://` link becomes a read-only calendar folder, refreshed
  every 6 hours by default (desktop: its own thread; Android: the periodic refresh job), replaced item
  by item from the download, with the last good copy kept when a refresh fails.
- BYOK AI (desktop): the AI button at the top right (or "AI chat" in the command palette) opens the suite's
  chat panel; the connections form keeps the key in the system keychain. The model gets the MCP server's tools
  (`localagenda-ops`, shared with the CLI) and the visible range's events and open tasks, within a budget. Read
  tools run at once and go back to the model; write tools become a proposal, one line per change, that the
  user applies or discards. Applied changes go through the calendar thread like any edit, carry the
  connection's name in `X-LOCALAGENDA-ORIGEM` and are undone in one step; a change is refused when the item
  changed after the model read it. The model is told never to claim a change and, with no calendar that
  accepts changes, that it cannot make any; the app's own "Nothing was changed" line follows every answer
  that brings nothing to apply.

## Known gaps today

- Desktop: editing a repeating event changes the whole series.
- Desktop: closing the window, or signing out, with an editor open discards what was typed, without asking. The AI
  conversation is never saved, and an update does not wait for text typed in the chat box, nor
  for an AI proposal whose panel was closed. A change the disk refuses while the app closes is lost without a word.
- Desktop reminders: when Windows notifications are off for the whole system (Settings > System >
  Notifications), none show; the Reminders dialog says so. On Linux a ringing reminder plays the
  desktop's alarm sound once (no loop), the agent starts from an autostart entry (no systemd user
  service yet), and with "Run in the background" off there are no reminders. Uninstalling does not
  remove the autostart entry: switch it off first.
- Android system calendar copy: it is read-only (edit in Local Agenda), events carry no link back to the
  app, and an occurrence further than a year ahead appears once the window reaches it.
- Android: a reminder rings as an alarm per calendar (a switch on the phone), not per reminder; editing one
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
- A folder another program keeps (one `.ics` per item, rewritten by that program) is writable until you
  mark it read-only; until then the program's next rewrite undoes an edit made in the app.
- Subscriptions: no editing of the link or the interval after subscribing (subscribe again instead); the
  CLI and MCP server read a subscription but never refresh it; the desktop refreshes only while its
  window is open (the reminder agent does not), Android every 15 minutes at most through its refresh job. On Android the first
  download of a large feed is written slowly through the system's folder access (a few hundred items take minutes).
