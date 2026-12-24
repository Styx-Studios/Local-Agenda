# AGENTS.md — Local Agenda

Craft app of the Local suite: offline calendar, tasks and reminders, no account, synced by folder
(one calendar = one folder of `.ics` files). Pure Rust + forked egui. Design and decisions:
`docs/planos/local-agenda.md` in dev-notes; phases 1 to 5 released (core + CLI/MCP, Android, desktop window, desktop reminders and extras); the window shows
agenda, day, week, month, tasks, trash and conflicts, with the BYOK AI chat. Status of each phase: `ROADMAP.md`. Born from `local-app-template`.

## How work reaches `main` (common to every Local app)

This repository is one of the Local apps. The suite-wide rules live in the maintainer's private
`dev-notes` repository (`AGENTS.md`, `MEMORY.md`, `docs/git-protocol.md`, `docs/planos/padrao-craft.md`).
**If you are an agent and that repository is not on this machine, stop and ask the maintainer before
changing anything:** the rules below are the summary, not the whole.

- **Never in the main checkout.** Work in a worktree `<root>/worktree-claude/<repo>-<topic>` on a
  branch `claude/<topic>`, created from an up-to-date `origin/main`; push the branch. The main
  checkout stays clean on `main`. Nothing is committed directly to `main`.
- **Commits:** in Portuguese, one intent per commit, no `Co-Authored-By`. Everything published in the
  repository (README, ROADMAP, docs, code comments, this file) is in English.
- **Local gate before every push:** `cargo xtask ci` (format, clippy with `-D warnings`, build, unit
  and kittest tests, the app's own checks, `cargo deny`, the `local-libs` mirror check). Never
  `cargo fmt --all`: it reformats the vendored code in `libs/`. Changed `packaging/`? The gate still
  runs: tests read the `.wxs`, `.desktop` and metainfo files.
- **Release only through `release.sh`** (`Styx-Studios-Crates/scripts/release.sh <app> <branch> <X.Y.Z>`
  in `dev-notes`): it merges the green branch, bumps the version, waits for CI on `main` and pushes
  the tag; GitHub Actions builds and publishes. Never create a tag or a release by hand. Changes that
  do not alter the binary (docs, this file, README, workflows, `deny.toml`) need no release: open a
  pull request from the `claude/<topic>` branch, wait for green CI and merge it; no version bump, no tag.
- **Delivery standard** for code and UI:
  - a clean-context review of each unit before the next one;
  - a test that fails without the change for every bug, and a test for every new function;
    `cargo test` never reads or writes the user's real settings, files or AI connections;
  - UI: a visual pass in light and dark, at the window's minimum width and at about 1100 px, using
    mouse **and** keyboard;
  - accessibility: every new or touched control has a name, the right role and works from the
    keyboard (visible focus, Tab order, Enter/Space, Esc), with an automatic kittest check on the
    AccessKit tree;
  - docs that the change made false (README, ROADMAP, this file) fixed in the same change.
- **Dependencies:** every added, removed or updated dependency needs the committed `Cargo.lock` and a
  line in the suite's dependency inventory (kept in a private repository of the organization). No git dependencies.
- **Shared code** (`craft-update`, `craft-mcp`, `craft-ai-ui`, `craft-icons`, `craft-palette` under
  `libs/craft-libs/crates/`, the fonts under `assets/craft-fonts/`, and `libs/local-ai/` where the app
  has it): these are mirrors of `Styx-Studios/local-libs` and `Styx-Studios/local-ai`. Change them at
  the source and sync; `scripts/check-mirror.sh` fails otherwise.
- **Secrets:** never read, copy or print keys, keystores, passphrases or `.env` files.

## Rules
- **No git sources:** no dependency may point to `git+` (CI checks it; this applies to the root
  `Cargo.lock` and to the one in `libs/craft-libs`). Everything comes from crates.io (pinned by the lock) or from
  `libs/` (vendored).
- **egui/winit/craft-libs from the vendored fork**, never from crates.io; never `lab-ui`.
- **craft-update, craft-mcp, craft-ai-ui and craft-tray have a single source** (`Styx-Studios/local-libs`): the copy in `libs/craft-libs/crates/{update,mcp,ai-ui,tray}`
  is a mirror — changes are made at the source and replicated with `scripts/sync.ps1 -Mode push`.
- **Never-crash:** no `unwrap`/`expect`/`panic!`/`unreachable!`/`todo!` outside tests (clippy
  blocks them), `unsafe` forbidden in the app (`#![deny(unsafe_code)]`; the tray's Win32 calls live in `craft-tray`). Every input (path, file, argument) is hostile until proven
  otherwise.
- **No test touches the system of whoever runs it:** not the scheduled toasts, the registry, the autostart, the agent,
  the real config and cache folders, the updater's files, the keychain, the network or a native dialog (an old test
  build once erased the maintainer's real reminders). What reaches them is either not compiled in the tests
  (`ai/live.rs`, `config_dir`, `new_updater`, `fetcher`, `folder_dialog`: the tests have their own) or refuses in them
  at its first line (the tray and the agent too); `LocalApp::new`, called by `main` alone, is the only app that is `live`. `ui_tests/system.rs` checks
  it on the text of the sources, `tests/` included: a new way to the system goes in its lists, and a `use` gives nothing
  another name unless it is in `RENAMED`. `testutil::tempdir` goes away with the test.
  Never run the program in a test without an argument or with `--agent`.
- **`answer_opengl_probe` is the first statement of `main`:** `graphics::Launch` starts a copy of the program to try the
  OpenGL driver, and whatever came before would run in the copy too. A test in `main.rs` reads the source for it, and
  `tests/opengl_probe_copy.rs` runs the copy (Windows).
- **Disk:** on the maintainer's workstation the `target/` policy of `dev-notes` (`MEMORY.md` §4) applies; elsewhere, `cargo clean` when done.

## Structure
- `apps/localagenda` — the app: `main.rs` (OpenGL probe, args, icon, and `launch`: the window through
  `craft_platform::graphics::Launch`, with the message of a window that never opens in the user's language and the record
  `graphics.log` in the config folder), `closing.rs` (see "Closing the app"), `app.rs` (state), `frame.rs` (the frame: panels,
  `logic`), `shell.rs` (menus, About with update), `suite.rs` (search, AI, theme and gear in the bar; Ctrl+K palette commands), `nav.rs` (toolbar, and the one shortcut table that the keys, the menus and the palette use), `sidebar.rs`,
  `status.rs` (failure with Dismiss, notice with Undo; long texts are cut, the buttons stay in the window), `views/` (agenda, day/week grid, month, tasks, trash, conflicts),
  `dialogs/` (editors, calendar, confirmations, `settings` = language, theme, view and the background agent; `background` = the "Run in the background" switch, the same one in Settings and in Reminders, which calls `autostart::Switch` (`Record` in tests: never touches HKCU); `frame` makes sure it fits in the window with buttons always visible),
  `draft/` (pure forms), `range.rs`/`layout.rs`/`taskgroups.rs`/`entries.rs` (pure rules, with tests),
  `store.rs` + `worker.rs` (the thread that reads and writes the folders; the UI only sends `Cmd` and draws `Reply`),
  `subscriptions.rs` (its own thread that refreshes expired subscriptions; `fetch.rs` = the only calendar network access,
  ureq/rustls from craft-update, https only, 8 MiB cap), `lock.rs` (lock and reason for a read-only calendar),
  `prefs.rs` (JSON with the folder list, language, theme, view, window size, the calendars that ring and
  whether the agent is on, in `%APPDATA%\localagenda`), `remind/` (phase 4: `plan` = the Android planner's rules,
  `windows` = scheduled toasts via WinRT + AUMID in HKCU, `linux` = notify-rust/zbus, `agent` = `--agent` with lock
  `agent.lock` and a 15 s tick, `restart` = the agent follows updates (program replaced on disk → relaunches the
  new one and exits; `agent.version` next to the lock; the window asks an older agent for `agent.restart` and stops the 0.9 one, which
  does not write a version: `LocalApp::old_agent` writes background-off to disk until it exits, without touching the window's value), `tray` = the agent's icon through `craft-tray` (the Windows notification area; on Linux a pure-Rust StatusNotifierItem, absent where the desktop has no tray host) with the `icons/tray/` glyph from `styx/tray-icons`, `autostart` = the agent's `craft-tray` entry (the user's `Run` key on Windows, `~/.config/autostart` on Linux), `window` =
  replan on change and deliver on a thread), `i18n.rs`, `i18n_guard.rs`,
  `ai/` (BYOK AI: `mod` = state, sending, read rounds, Apply and `Unchanged` (the app's "Nothing was changed" line after an answer with nothing to apply, the panel's note under that answer and never sent back to the model: the model's prose never confirms a change; with no connection the failure offers the form); `turn` = prompt with the MCP tools, context of the
  visible range, reading `tool_calls`; `planner` = `Agenda` from `localagenda-ops` over the window's reads, which
  records `Change`s instead of writing; `panel` = the `craft-ai-ui` panel with the proposal, and the connections form;
  `backend` = the seam, `live` = `local-ai` behind it (network, keychain), replaced by canned replies in tests), `worker::Cmd::Batch` (batch with its inverse for undo),
  `pickers.rs`, `fonts.rs`, `suite_entry.rs` (the app's entry in the catalogue), `ui_tests/` (kittest; with
  `LOCALAGENDA_QA_RENDER=1 cargo test -p localagenda -- --test-threads=1` writes PNGs to `target/qa/`),
  `build.rs` (icon/VERSIONINFO, i18n catalogues, fonts)
- `crates/core` (`localagenda-core`) — the core, no UI or i18n, simple types (ready for UniFFI): model,
  vdir, tolerant `.ics` (`ics/`), model↔tree conversion with writes that only touch what changed (`convert/`),
  conflicts, trash, origin, recurrence (`rrule`), local index, `.ics` import/export, read-only
  (`read_only` in `calendar.json`, refused on the write path) and subscription by link (`subscribe`: the core does not
  use the network; it applies the downloaded text, one file per UID, and keeps the state in `.subscription.json`)
- `crates/ffi` (`localagenda-ffi`) — UniFFI bridge from the core to Android, its own workspace (UniFFI is MPL and only
  goes into the `.so`): callback `DirCallback` (the SAF folder), object `AgendaCalendar`, times as text (doc in `lib.rs`)
- `android/` — Android app (Kotlin + Compose): `saf/SafDir` (folder through `DocumentsContract`, writes via temp file +
  rename), `work/` (15-min `RefreshWorker`, which also refreshes subscriptions through `Subscriptions` +
  `SubscriptionNet`, https only), `alarm/` (schedule of the next reminders in protected storage, boot/time/timezone receivers, service
  that rings), "Reminder health" screen, `mirror/` (opt-in, one-way copy into the system calendar: its own
  account with no network, with an authenticator and sync adapter, written as a sync adapter; the pure diff lives in `logic/Mirror.kt`). Local build (SDK and the `agenda35` emulator in `C:\Android`, see `MEMORY.md` in dev-notes, Windows machine): `cd android && ANDROID_HOME=C:/Android ./gradlew testDebugUnitTest assembleDebug`
  (`-PagendaAbis=x86_64` limits the ABIs day to day). Own CI: `android-ci.yml`; the signed APK comes out of the
  `android` job of `release.yml` (secrets `KEYSTORE_*`; without them the release goes out without an APK). `versionName` = tag version.
- `crates/ops` (`localagenda-ops`, layer 1) — the tools (name, description, schema, `call`) and the JSON operations
  over the `Agenda` trait: the CLI session writes immediately; the window's `ai::planner` only records them for the user to apply
- `crates/cli` (`localagenda-cli`) — `list`/`add`/`import`/`export`/`conflicts` and `mcp` (stdio, `craft-mcp`);
  the tools and the subcommands call the same functions from `localagenda-ops`
- Layers registered in `xtask/src/layers.rs` (`TABLE`); `cargo xtask layers` enforces registration and dependency direction
- `libs/` — vendored forks: `craft-libs` (with `crates/update` and `crates/ai-ui` mirrored from `local-libs`), `local-ai`
  (mirror of `Styx-Studios-Crates/local-ai`, BYOK client; same bytes the sibling apps vendor),
  `egui` 079906a, `winit` 3fd7ae6, `winprint.rs`, `rustls-rustcrypto`
- `assets/` — `app-icon/` (the calendar icon; the Android adaptive icon redraws it as vectors), `craft-fonts/` vendored (build input `CRAFT_FONTS_DIR`),
  `ATTRIBUTION.md`
- `i18n/locales/` — TSV catalogues `context⇥EN source⇥translation`, embedded by `build.rs`
- `packaging/` — Windows (WiX/MSI), Linux (AppImage/deb/rpm/tar), Arch (PKGBUILD)
- `scripts/` — `nascer-app.ps1` (parametric renaming of the template); `smoke-cli.sh` (smoke test of `localagenda-cli`,
  with `RUN=qemu-aarch64` it runs the ARM64 binary; used in CI and in the release)
- `xtask/` — `ci`, `fmt`, `assets`, `layers`, `version`, `ico`
- `scripts/check-mirror.sh` — checks the crates and assets (`craft-fonts`) mirrored from `local-libs` against the source (CI and `xtask ci`)

## Closing the app

The window has no tray (the icon is the agent's), so the X closes it for real; File > Quit, the palette's Quit and an
update take the same way. None asks anything. The frame that sees the request saves the preferences and the window's
size; `on_exit` then waits up to 5 s for the changes the calendar thread still has to write.

- **An update** waits (`Updater::show_if`) while `LocalApp::holds_open_work` says so: an event or task editor open (not
  one that only shows a read-only item), a calendar or subscription form with something typed or chosen, a folder dialog
  open or just answered, a drag with the button down, a change on its way to a folder or the reminders on their way to the
  system (neither once stuck for a minute, nor when its thread broke down), an AI request running, an AI proposal in the
  open panel, a connections form with something typed, and the bar's Undo of an AI batch while it shows. New state that a
  close would lose goes there, with a test; nothing in it may last for ever, nor hold the update out of sight.
- **The end of the Windows session** never reaches `on_exit`: `on_session_end` writes the preferences (window size
  included, and the background switch as the user has it), waits up to 1 s for the calendar thread, and writes the
  preferences again if a subscription came in, at `Query` and again at `Ending`. No question, no `CancelClose`, no panic.
  The agent is another process: Windows ends it, the scheduled toasts stay with Windows, and the `Run` key starts it at
  the next sign-in.
- **What the limits cover:** the 5 s of an exit and the 1 s of a phase are for the calendar thread alone. A save of the
  preferences is on the window's thread: the first one, and the one of an exit, insist up to 0.7 s with a file that
  something holds (`craft-atomic`, Windows); one refused before and those of the end of the session try once, and a phase
  never repeats a save it just saw refused. The flush to the disk (`sync_all`) has no limit: a disk or a network folder
  that does not answer can take longer than Windows gives.
- **What a close still loses:**
  - a form being filled in (the X and the end of the session ask nothing);
  - the AI conversation with what is typed in its box (an update does not wait for that either: `ChatPanel` does not
    tell), the chat's own "Undo" of the last AI batch, and an AI proposal (an update does not wait for one whose panel
    was closed);
  - a change to a folder that does not answer in the time above. An AI batch that takes more than a minute without an
    answer counts as stuck: the update no longer waits, and the exit cuts it after 5 s. Each `.ics` is whole, but the
    batch stops halfway, with no Undo;
  - a change or preferences that the disk refuses during the close (disk full, access denied): the window is gone, and
    nobody is told (the code logs it, but the app installs no logger: the line goes nowhere). The same goes for a change lost with a calendar thread that broke down;
  - reminders half handed to Windows by an X or by the end of the session (the old ones leave first). They, and the
    reminders of a change made right before closing, are planned by the agent, or by the next opening when the agent is
    off.
- The app's own files are replaced whole through `craft-atomic` (temporary file, flush, rename). Preferences the disk
  refuses are not taken as saved: the bar says so once, they are tried again every 10 s and at the exit, and the notice
  goes when they are saved.

## Build
```
cargo build --locked          # debug
cargo test --locked           # the vendored sources are always used (.cargo/config.toml), same as CI
cargo xtask ci                # the local gate: the same as CI (fmt, clippy, build, assets, layers,
                              # tests, cargo-deny, local-libs mirrors)
packaging/windows/package.ps1 # MSI + portable (Windows)
packaging/linux/package.sh    # AppImage/deb/rpm/tar (Linux)
```

## Assets
- No proprietary product assets (Adobe and the like). Only own work, public domain/CC0,
  CC-BY with attribution, OFL or permissive (MIT/Apache).
- Every asset has a line in `assets/ATTRIBUTION.md` in the same commit (`cargo xtask assets` checks it;
  `libs/` is a vendored tree and carries the attribution of its origin).
- Fonts beyond what egui embeds live in craft-fonts (vendored in `assets/craft-fonts`).

## Upstream and the `C:\Dev\storytold` folder

Mentions of `storytold/*` in code, comments, docs and attributions (NOTICE/ATTRIBUTION) are
historical reference and a license obligation. **Nothing** is read from `C:\Dev\storytold` in build, test
or release: everything comes from the repository itself (crates.io pinned by the lock + `libs/`/`assets/craft-fonts`
vendored). That folder exists only as a local reference for the `sync-upstream` skill.
