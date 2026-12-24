//! Local Agenda - calendar, tasks and reminders that work offline (Rust + egui, no account, no
//! telemetry, no third-party servers). The window shows the calendar folders the user lists (agenda,
//! day, week, month, tasks, trash, conflicts); the core and the
//! command-line tool (`localagenda-cli`) live in `crates/`.
//!
//! Usage: `localagenda [--agent] [--version] [--help]`. `--agent` runs the reminders agent (no
//! window; an icon in the tray), see [`remind::agent`].
//!
//! On Windows, release builds are GUI-subsystem programs: launching the app opens no console
//! window. Their `--help` / `--version` output then has no console to go to; use a debug build or
//! a terminal that captures the child's output.
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]
// No `unsafe` in the app: the tray's Win32 calls live in `craft-tray`.
#![deny(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod ai;
mod app;
mod clock;
mod closing;
mod colors;
mod dialogs;
mod draft;
mod entries;
mod fetch;
mod fonts;
mod frame;
mod i18n;
#[cfg(test)]
mod i18n_guard;
mod layout;
mod lock;
mod nav;
mod pickers;
mod prefs;
mod range;
mod remind;
mod shell;
mod sidebar;
mod status;
mod store;
mod subscriptions;
mod suite;
mod suite_entry;
mod taskgroups;
#[cfg(test)]
mod testutil;
#[cfg(test)]
mod ui_tests;
mod views;
mod worker;

use std::path::Path;
use std::process::ExitCode;

use app::LocalApp;
use craft_platform::graphics::{FailureText, Launch, OpenGlProbe};
use suite_entry::APP;

/// Reverse-DNS app id: the Wayland app id, the `.desktop` file and the hicolor icon name. It must
/// match `packaging/linux/com.localagenda.app.desktop` and the MSI's icon/registry names.
const APP_ID: &str = "com.localagenda.app";

/// The window, taskbar and Dock icon, committed by `packaging/icons.sh`. The 256 px hicolor entry
/// is the runtime icon; the ICO built from the same SVG is the executable's (see `build.rs`).
fn app_icon() -> egui::IconData {
    let png: &[u8] = include_bytes!("../../../assets/app-icon/hicolor/256x256/apps/com.localagenda.app.png");
    eframe::icon_data::from_png_bytes(png).unwrap_or_default()
}

const HELP: &str = "\
localagenda - calendar, tasks and reminders that work offline

USAGE: localagenda [OPTIONS]

OPTIONS:
      --agent      run the reminders agent (no window): it keeps the reminders going in the
                   background and starts with the system when the Reminders dialog says so
  -h, --help       print this help and exit
      --version    print the version and exit

The calendar folders you add are remembered in the preferences file (LOCALAGENDA_CONFIG_DIR moves it).
The interface language follows the system's; View > Language picks another one, and the About window
(Help menu) checks for updates. Updates install from the GitHub releases of Styx-Studios/Local-Agenda.
";

fn main() -> ExitCode {
    // First of all. Windows: `Launch` may start a copy of this program just to see whether the OpenGL driver
    // loads; in that copy this ends the process. Whatever came before would run in the copy too.
    let opengl = craft_platform::graphics::answer_opengl_probe();

    // Windows: the update helper is a copy of this program started with `--finish-update`. Nothing
    // else runs in that mode, and nothing at all happens off Windows.
    if let Some(result) = craft_update::self_update::finish(&APP, &std::env::args_os().skip(1).collect::<Vec<_>>()) {
        std::process::exit(i32::from(result.is_err()));
    }
    // Nothing but these flags is accepted: a born app grows its own arguments here (a library
    // directory, files to import, .) and rejects what it does not know.
    let mut unknown = Vec::new();
    let mut agent = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--agent" => agent = true,
            "--version" => {
                println!("{} {}", APP.id, env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "-h" | "--help" => {
                print!("{HELP}");
                return ExitCode::SUCCESS;
            }
            other => unknown.push(other.to_string()),
        }
    }
    if !unknown.is_empty() {
        for option in &unknown {
            eprintln!("{}: unknown option `{option}`", APP.id);
        }
        eprintln!("\n{HELP}");
        std::process::exit(2);
    }
    if agent {
        std::process::exit(remind::agent::run());
    }

    // Who draws the window frame: this is the suite's one decision (the desktop on Windows, macOS
    // and X11; on Wayland, the compositor when it offers server-side decorations, the app on GNOME's
    // Mutter). `LOCALAGENDA_TITLEBAR=app|system` overrides it.
    let choice = craft_window::Choice::probe(craft_window::Prefix::new("LOCALAGENDA"));
    // The window comes back the size it was closed at (maximized or not); the first run opens one
    // big enough for the week grid.
    let prefs = prefs::Prefs::load_from(&prefs::prefs_path());
    let window = prefs.window.unwrap_or(prefs::WindowSize::FIRST);
    let viewport = craft_window::decorate(
        egui::ViewportBuilder::default()
            .with_title(APP.name)
            .with_inner_size(window.inner_size())
            .with_maximized(window.maximized)
            .with_min_inner_size(prefs::WindowSize::MIN)
            .with_icon(app_icon())
            .with_app_id(APP_ID),
        choice.frame(),
    );
    let frame = choice.into_frame();
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    launch(opengl, &prefs, &prefs::config_dir()).run_to_exit_code(options, Box::new(move |cc| Ok(Box::new(LocalApp::new(cc, frame)))))
}

/// How the window opens (see `craft_platform::graphics`). On Windows: never Vulkan, OpenGL only where DirectX 12 has
/// no usable GPU and its driver loads in a copy of the app, and a second start when the first finds no graphics. When
/// nothing opens, a message says so, in the language of the preferences: this sets it, for the interface as well. The
/// record of the start's graphics goes to `settings`, the config folder (the app has no log).
fn launch(opengl: OpenGlProbe, prefs: &prefs::Prefs, settings: &Path) -> Launch {
    i18n::set_language(&prefs.language);
    // A relative folder (no profile in the environment) would leave the file wherever the app was started from.
    let record = settings.is_absolute().then(|| settings.join("graphics.log"));
    Launch::new(APP.name).probe_opengl(opengl).record_in(record).failure_text(failure_text())
}

/// What the person reads when no graphics could open the window, in the current language.
fn failure_text() -> FailureText {
    FailureText::default().translated(|source| i18n::tr(source).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_id_is_reverse_dns_and_matches_the_desktop_file_name() {
        assert_eq!(APP_ID, "com.localagenda.app");
        assert_eq!(APP_ID, format!("com.{}.app", APP.id));
    }

    /// The copy of the app that tries the OpenGL driver runs `main` down to this line, so nothing may come before it:
    /// not a file, a look at the arguments or the agent.
    #[test]
    fn main_answers_the_opengl_probe_first() {
        assert_eq!(craft_platform::graphics::main_answers_first(include_str!("main.rs")), Ok(()));
    }

    #[test]
    fn the_message_of_a_window_that_never_opens_is_translated() {
        for lang in &i18n::LANGUAGES {
            i18n::set_language(lang.code);
            let _ = FailureText::default().translated(|source| {
                assert!(lang.code == "en" || i18n::tr(source) != source, "{}: no translation of {source:?}", lang.code);
                String::new()
            });
        }
        i18n::set_language("en");
    }

    /// The message comes before there is an app, so the language has to be set by then; and the app that opens keeps it.
    #[test]
    fn the_launch_speaks_the_language_of_the_preferences_and_so_does_the_app() {
        let folder = testutil::tempdir("launch");
        for (code, title, later) in [("pt-br", "O {app} não abriu", "Adiar"), ("en", "{app} could not start", "Snooze")] {
            i18n::set_language("es");
            let prefs = prefs::Prefs { language: code.into(), ..Default::default() };
            let launch = format!("{:?}", launch(craft_platform::graphics::answer_opengl_probe(), &prefs, &folder));
            assert!(launch.contains(title), "{code}: {launch}");
            assert!(launch.contains(&format!("{:?}", APP.name)) && launch.contains("graphics.log") && launch.contains("OpenGlProbe"), "{launch}");
            assert_eq!(tl!("Snooze"), later);
            let file = folder.join("prefs.json");
            prefs.save_to(&file).unwrap();
            let _app = LocalApp::with(&egui::Context::default(), craft_window::Frame::Desktop, Some(file), localagenda_core::Zone::UTC);
            assert_eq!(tl!("Snooze"), later, "the app that opens changed it");
        }
        let relative = format!("{:?}", launch(craft_platform::graphics::answer_opengl_probe(), &prefs::Prefs::default(), Path::new("localagenda")));
        assert!(!relative.contains("graphics.log"), "a relative folder leaves the file wherever the app was started from: {relative}");
        i18n::set_language("en");
    }

    #[test]
    fn help_documents_the_flags_the_parser_accepts() {
        for flag in ["--agent", "-h", "--help", "--version"] {
            assert!(HELP.contains(flag), "{flag} is parsed but not documented");
        }
    }
}
