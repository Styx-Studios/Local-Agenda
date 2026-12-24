<h1 align="center">Local Agenda</h1>

<p align="center">
  Calendar, tasks and reminders that work offline, with no account; syncs through any folder.<br>
  <a href="#status">Status</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#the-command-line-tool-and-the-mcp-server">CLI and MCP</a> ·
  <a href="#ai-with-your-own-key">AI</a> ·
  <a href="ROADMAP.md">Roadmap</a>
</p>

## Status

**Early: phase 5 of 5.** There is an Android app (calendars as folders, agenda/day/3-day/week/month
views, events and tasks, trash, conflicts, alarms and reminders that survive Doze and reboots), a
desktop window for Windows and Linux (the same views, editors, trash with undo and conflicts) with
reminders that keep working with the window closed (a background agent in the tray; Windows shows them
even with the agent off), and a command-line tool with an MCP server, so an AI assistant can read and
write your calendar folders. The desktop window also has an [AI chat with your own key](#ai-with-your-own-key)
that proposes changes you apply or discard. See the [roadmap](ROADMAP.md).

On Windows it needs Windows 10 version 1709 or later, 64-bit; without DirectX 12 and without OpenGL 3.3 the
window is drawn by the CPU.

The Android APK is attached to each release (`localagenda-android-<version>.apk`); install it from
the file. Android asks you to allow installs from your browser or file manager the first time.

### Updating on Android

Every release carries one APK, `localagenda-android-X.Y.Z.apk`, signed with the same key and with a
higher version code than the one before, so it installs over the copy you have and keeps your
settings. Your calendars are folders of your own and are never touched by an update. Two ways to
get it:

- **In the app:** Settings → Updates. Off until you turn it on; then the app asks GitHub at most once a day,
  shows the new version and downloads and installs it only when you tap Update.
- **[Obtainium](https://github.com/ImranR98/Obtainium):** add the app with the source URL
  `https://github.com/Styx-Studios/Local-Agenda`. No filter is needed: the APK is the only one in the
  release, and the tag `vX.Y.Z` is the app's version.

Pick one of the two for each app. Both install the same file, but Android lets only the app that
installed the current version update it without asking; if the in-app updater and Obtainium take
turns, each one has to ask for confirmation every time, and Obtainium's background updates can stay
pending until you open it and confirm.

Why another calendar: Outlook and Google Calendar need an account and a cloud; the calendars on
Linux and Android depend on a provider or a CalDAV server. Local Agenda keeps your data in plain
files you own, works with no network, and lets you sync with whatever you already use.

## How it works

- **One calendar is one folder.** Inside it, one `.ics` file per event or task (standard iCalendar,
  with a `UID`) and a small `calendar.json` with the calendar's name and color. It is the same
  layout as `khal` and `vdirsyncer`, so those tools can read it too (and `vdirsyncer` can bridge to
  Google or Nextcloud if you want that).
- **Sync is the folder's job.** Put the folder where Syncthing, OneDrive, Google Drive or any other
  tool keeps it in sync. The app never talks to a calendar server; the one exception is a calendar
  you subscribe to by link, which it only downloads (see [Network and privacy](#network-and-privacy)).
- **Conflicts are per item.** If two devices change the same event, your sync tool leaves a copy
  (Syncthing `sync-conflict`, OneDrive `-<MACHINE>`, Drive `(1)`). Local Agenda recognizes these,
  shows both versions and never throws one away.
- **Careful writes.** A file is written to a temporary name and renamed; items that did not change
  are not rewritten; properties the app does not know are kept as they are. Other files in the
  folder (notes, `.stversions`, temporary sync files) are ignored.
- **Read-only calendars.** Mark a calendar read-only (`"read_only": true` in its `calendar.json`) and
  nothing in it can be changed: by you, by the app, or by an agent. A subscribed calendar (an `.ics` link
  from a school, a team or a holidays site) is read-only too, and shows when it was last updated.
- **Delete goes to a trash.** Removed items move to `<calendar>/.lixeira/` and stay until you empty it.
- **Recurrence** follows RFC 5545 (`RRULE`, `EXDATE`), expanded with a limit.
- **Agents are marked.** An item created or changed by an agent carries `X-LOCALAGENDA-ORIGEM`, so
  you can see what the assistant did.

### Keyboard only and screen readers

`Tab` and `Shift+Tab` walk every control of each view and dialog, and `Space` or `Enter` activates the focused
one; a test walks them on every change, so a control that Tab cannot reach fails the build. Each event in the
day, week and month views is a Tab stop that announces its title and times, and `Enter` opens it; `Enter` in an
editor's title saves it. Single keys switch views (`1` to `4`, `5` for tasks), `T` goes to today and `N` makes a new
event; the View and File menus show them, and Edit › Undo (Ctrl+Z) takes back what the bottom bar offers to undo. Controls announce a
name and a role to screen readers through AccessKit (UI Automation on Windows, AT-SPI on Linux). We have not yet
run the app end to end with NVDA, Narrator or Orca: if something reads wrong or cannot be reached, please open an
issue.

## The command-line tool and the MCP server

`localagenda-cli` has `list`, `add`, `import`, `export` and `conflicts`, and `mcp`, which speaks the
Model Context Protocol over stdio with no network access:

```sh
localagenda-cli mcp --calendar ~/calendars/work ~/calendars/family --write ~/calendars/work --origin my-assistant
```

Every calendar given with `--calendar` can be read and changed. To let an assistant change only some,
list those with `--write` as well: then only they can be changed and writes anywhere else are refused (in this example the family calendar is read-only).
Tools: `list_calendars`, `list_events`, `find_free_slots`,
`create_event`, `update_event`, `move_event`, `cancel_event` (to the trash), `list_tasks`,
`create_task`, `complete_task` and `list_conflicts`. Times follow the `TZ` environment variable.

Prebuilt CLI binaries (Windows, Linux x86_64 and a static Linux ARM64 one for small servers and
phones running Termux) are attached to each release, with their SHA-256 in the release's `SHA256SUMS.txt`.

A text in an event or a message can try to make an agent create things you did not ask for. That is
why agent changes are marked and nothing is ever deleted for real.

## AI with your own key

The desktop window has an AI chat (the AI button at the top right, or "AI chat" in the command
palette). It works with a provider and a key you bring (Gemini, OpenAI, Groq, OpenRouter, OpenCode or
any OpenAI-compatible address); there is no Local Agenda server in between. The key stays in your
operating system's keychain.

The model gets the same tools as the MCP server, so "move my dentist to Friday 3pm" really moves it,
but never by itself:

- What the model wants to change is shown first, one line per change, with Apply and Discard. Nothing
  is written until you apply.
- Applied changes go through the same path as your own edits, carry the connection's name in
  `X-LOCALAGENDA-ORIGEM`, and one Undo (the button, or Ctrl+Z while the bottom bar offers it) takes
  them all back. Nothing is deleted for real: a cancelled event goes to the trash.
- Only the app says that something changed. When an answer brings no change to apply, the chat shows
  "Nothing was changed", whatever the answer says; with no calendar that accepts changes, it also says
  how to add one.

## Network and privacy

- No account, analytics or crash reporting. The CLI and the MCP server use no network.
- The AI chat sends nothing until you save a connection and ask something. Then the question, the
  conversation and what the window shows (the events of the visible range and your open tasks, cut to
  a budget) go to the provider you chose, and so do the results of the read tools the model calls.
- The desktop window asks GitHub for a newer version when it starts, like the other Local apps.
- The Android app's updater is off by default (Settings): when on, it asks GitHub for the latest
  release and checks the APK against the release's `SHA256SUMS.txt`.
- Calendar subscriptions are the only other use of the network, and only for links you subscribed to
  yourself (File > Subscribe to a calendar by link... on the desktop, Add calendar > Subscribe by link
  on Android). Each one is fetched every 6 hours unless you pick another interval, and when you ask for
  "Refresh now". The request goes over HTTPS only (`webcal://` is read as `https://`, `http://` is
  refused, redirects too), carries no cookies and nothing about you, gives up after a time limit or five
  redirects, and refuses a calendar larger than 8 MiB. The desktop uses the same HTTPS client and TLS as
  its updater; Android uses the system's. Refreshing runs in the background (the window's own thread on
  the desktop, the periodic refresh job on Android), never while you wait.
- A subscription is a read-only folder: each refresh replaces its items with the downloaded ones (one
  file per item, written whole and only when it changed). A refresh that fails keeps the last good copy,
  and the calendar says when it was last updated and why the last try failed.

## Build from source

```sh
git clone https://github.com/Styx-Studios/Local-Agenda
cd Local-Agenda
cargo run --release -p localagenda-cli -- --help
cargo xtask ci           # all local checks
```

## How it is made

Local Agenda follows the same rules as every Local app: local files and no account, Rust only, one
self-contained repository per app, governed dependencies and releases built from a tag. Most
of the code is written by AI coding agents from written plans, reviewed
by the maintainer and held to the same checks and CI. The reasons for each decision:
[How we make the Local apps](https://github.com/Styx-Studios/.github/blob/main/profile/README.md#how-we-make-the-local-apps).

## License

MIT or Apache-2.0, at your option ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
Other Local apps: [the full list](https://github.com/Styx-Studios).
