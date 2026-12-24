//! The tests stay out of the system of whoever runs them: its reminders (the toasts Windows holds), the registry, the
//! programs that start with it, its settings and calendars, its keychain, the network and the native dialogs.
//!
//! Said of the text of the sources, so nothing of the system is touched to prove it: a test that called the real
//! thing to see it refuse would erase the person's reminders on the day the refusal is gone.

use std::path::{Path, PathBuf};

/// What reaches the system, as whole words of the Rust that says it, and the only files that may. A crate and a
/// function go by their bare name: with `use`, that is all a file needs to say.
const REACHES: [(&str, &[&str]); 38] = [
    ("rfd", &["pickers.rs"]),
    ("ureq", &["fetch.rs"]),
    ("fetch::fetch", &["store.rs"]),
    ("crate::fetch", &["store.rs"]),
    ("super::fetch", &[]),
    ("Http", &[]),
    ("net::", &[]),
    ("std::net", &[]),
    ("TcpStream", &[]),
    ("UdpSocket", &[]),
    ("chat_stream", &["ai/live.rs"]),
    ("list_models_with_key", &["ai/live.rs"]),
    ("key_for_models", &["ai/live.rs"]),
    ("set_key", &["ai/live.rs"]),
    ("load_all", &["ai/live.rs"]),
    ("save_all", &["ai/live.rs"]),
    ("winreg", &["remind/windows.rs"]),
    ("ToastNotification", &["remind/windows.rs"]),
    ("ToastNotificationManager", &["remind/windows.rs"]),
    ("ToastNotifier", &["remind/windows.rs"]),
    ("ScheduledToastNotification", &["remind/windows.rs"]),
    ("UI::Notifications", &["remind/windows.rs"]),
    ("notify_rust", &["remind/linux.rs"]),
    ("craft_tray", &["remind/tray.rs", "remind/autostart.rs"]),
    ("process::Command", &["remind/autostart.rs", "remind/agent.rs"]),
    ("process::{", &["tests/opengl_probe_copy.rs"]),
    ("process;", &[]),
    ("Updater::new(", &["app.rs"]),
    ("temp_dir()", &["testutil.rs"]),
    ("config_dir()", &["prefs.rs", "main.rs", "remind/mod.rs", "remind/agent.rs", "remind/window.rs"]),
    ("prefs_path()", &["prefs.rs", "main.rs", "app.rs", "remind/agent.rs"]),
    ("\"LOCALAPPDATA\"", &["worker.rs", "remind/windows.rs", "tests/opengl_probe_copy.rs"]),
    ("\"APPDATA\"", &["prefs.rs", "tests/opengl_probe_copy.rs"]),
    ("arboard", &[]),
    ("ShellExecuteW", &[]),
    ("ShellExecuteExW", &[]),
    ("xdg-open", &[]),
    ("webbrowser", &[]),
];

/// The only names a `use` may change: under another one, nothing here would be recognised.
const RENAMED: [&str; 7] = [
    "craft_ai_ui as ai_ui",
    "DragKind as Kind",
    "Kind as DragKind",
    "windows::Foundation::DateTime as WinDateTime",
    "conflicts::show as conflicts",
    "tasks::show as tasks",
    "trash::show as trash",
];

/// What no test may call, whatever stops it further down.
const NOT_IN_TESTS: [&str; 21] = [
    "LocalApp::new(",
    "LocalApp::build(",
    "Switch::System",
    "deliver(",
    "remind::test(",
    "schedule_test(",
    "register(",
    "agent_running()",
    "notifications_allowed()",
    "autostart::set(",
    "ENTRY.set(",
    "start_agent",
    "agent::run(",
    "window::start(",
    "Reminders::new(true",
    "craft_tray::spawn",
    "tray::spawn(",
    "open_window(",
    "ENTRY.set(",
    "ENTRY.set_for(",
    "arg(\"--agent\")",
];

/// Code that is not in the test program at all: the declaration, right after its `#[cfg(not(test))]`.
const LEFT_OUT: [(&str, &str); 5] = [
    ("ai/mod.rs", "mod live;"),
    ("pickers.rs", "fn folder_dialog("),
    ("prefs.rs", "pub fn config_dir()"),
    ("app.rs", "fn new_updater()"),
    ("store.rs", "fn fetcher()"),
];

/// Code that is, and refuses at its first line.
const REFUSES: [(&str, &str); 9] = [
    ("worker.rs", "fn cache_dir()"),
    ("remind/windows.rs", "pub fn register("),
    ("remind/windows.rs", "fn notifier()"),
    ("remind/linux.rs", "pub fn show("),
    ("remind/autostart.rs", "pub fn set("),
    ("remind/autostart.rs", "pub fn start_agent_from("),
    ("remind/tray.rs", "pub fn spawn("),
    ("remind/agent.rs", "pub fn run("),
    ("remind/agent.rs", "fn open_window("),
];

fn src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn source(name: &str) -> String {
    std::fs::read_to_string(src().join(name)).unwrap_or_default().replace('\r', "")
}

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rs_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Whether `line` says `what` in whole words.
fn says(line: &str, what: &str) -> bool {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let (first, last) = (word(what.chars().next()), word(what.chars().next_back()));
    line.match_indices(what).any(|(at, _)| {
        let (before, after) = (line[..at].chars().next_back(), line[at + what.len()..].chars().next());
        !(first && word(before) || last && word(after))
    })
}

/// The names that the `use` statements of `code` change ("a::b as c"), but for those of [`RENAMED`].
fn renamed(code: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (at, _) in code.match_indices("use ") {
        // Only a statement: nothing before it on its line but a `pub`.
        let before = code[..at].rsplit('\n').next().unwrap_or_default().trim();
        if before.is_empty() || before.starts_with("pub") {
            let statement = code[at + 4..].split(';').next().unwrap_or_default();
            let names = statement.split([',', '{', '}']).map(str::trim).filter(|name| name.contains(" as "));
            found.extend(names.filter(|name| !RENAMED.iter().any(|ok| name.ends_with(ok))).map(str::to_string));
        }
    }
    found
}

/// Whether the whole file is a test: those of `ui_tests` and `tests`, and the modules `main.rs` has for the tests alone.
fn is_test_file(name: &str) -> bool {
    let module = name.strip_suffix(".rs").unwrap_or(name);
    name.starts_with("ui_tests") || name.starts_with("tests/") || source("main.rs").contains(&format!("#[cfg(test)]\nmod {module};"))
}

/// What `text`, the source of `name`, reaches that it may not.
fn reached(name: &str, text: &str) -> Vec<String> {
    // A test may only run itself again.
    let code = |text: &str| -> Vec<String> {
        let lines = text.lines().filter(|l| !l.trim_start().starts_with("//") && !l.contains("Command::new(std::env::current_exe()"));
        lines.map(str::to_string).collect()
    };
    let all = code(text);
    let mut found: Vec<String> = renamed(&all.join("\n")).iter().map(|names| format!("{name}: another name, {names}")).collect();
    for line in &all {
        found.extend(REACHES.iter().filter(|(what, by)| says(line, what) && !by.contains(&name)).map(|(what, _)| format!("{name}: {what}")));
    }
    // The test files, and the tests at the end of the others.
    let tests = if is_test_file(name) { text } else { text.split_once("mod tests {").map_or("", |(_, tests)| tests) };
    for line in code(tests) {
        found.extend(NOT_IN_TESTS.iter().filter(|what| line.contains(**what)).map(|what| format!("the tests of {name}: {what}")));
    }
    found
}

#[test]
fn only_these_files_reach_the_system_and_no_test_calls_them() {
    let src = src();
    let mut files = Vec::new();
    rs_files(&src, &mut files);
    assert!(files.len() > 50, "the scan found only {} files", files.len());
    let mut found = Vec::new();
    for path in &files {
        let name = path.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
        if name != "ui_tests/system.rs" {
            found.extend(reached(&name, &source(&name)));
        }
    }
    let mut outside = Vec::new();
    rs_files(&src.join("../tests"), &mut outside);
    assert!(!outside.is_empty());
    for path in &outside {
        let name = format!("tests/{}", path.file_name().unwrap().to_string_lossy());
        found.extend(reached(&name, &std::fs::read_to_string(path).unwrap().replace('\r', "")));
    }
    assert!(found.is_empty(), "reaches the system:\n{}", found.join("\n"));
}

/// The scan itself: another name for a crate, or a test file without a `mod tests`, does not get past it.
#[test]
fn the_scan_sees_other_names_and_every_test_file() {
    let missed: Vec<_> = [
        ("views/day.rs", "use rfd as dialog;"),
        ("views/day.rs", "use {rfd as dialog};"),
        ("views/day.rs", "use local_ai::chat_stream as ask;"),
        ("views/day.rs", "use local_ai::{\n    Msg,\n    chat_stream,\n};"),
        ("views/day.rs", "use crate::fetch as get;"),
        ("views/day.rs", "let http = craft_update::Http::default();"),
        ("views/day.rs", "use std::net as wire;"),
        ("views/day.rs", "let socket = std::net::TcpStream::connect(to);"),
        ("views/day.rs", "use std::process;"),
        ("views/day.rs", "use windows::UI::Notifications::*;"),
        ("views/day.rs", "let toast = ScheduledToastNotification::CreateScheduledToastNotification(&xml, at);"),
        ("pickers.rs", "use rfd as dialog;"),
        ("remind/tray.rs", "use craft_tray::{\n    Art,\n    spawn as put,\n};"),
        ("remind/autostart.rs", "mod tests {\n    ENTRY.set(true)"),
        ("remind/autostart.rs", "mod tests {\n    ENTRY.set_for(true, program)"),
        ("testutil.rs", "crate::remind::deliver(&[], zone)"),
        ("i18n_guard.rs", "crate::remind::register();"),
        ("tests/any.rs", "remind::agent::run();"),
        ("tests/any.rs", "command.arg(\"--agent\");"),
    ]
    .into_iter()
    .filter(|(name, text)| reached(name, text).is_empty())
    .collect();
    assert!(missed.is_empty(), "not seen: {missed:#?}");
    let clean = "use craft_ai_ui as ai_ui;\n// rfd::\nlet perfdata = network::fetched(chat_streams);";
    assert_eq!(reached("views/day.rs", clean), Vec::<String>::new());
}

#[test]
fn what_reaches_the_system_is_off_in_the_test_program() {
    let mut on = Vec::new();
    for (name, what) in LEFT_OUT {
        let text = source(name);
        // Every declaration of it is either left out of the tests or the tests' own.
        let all = text.matches(&format!("\n{what}")).count();
        let out = text.matches(&format!("#[cfg(not(test))]\n{what}")).count();
        let double = text.matches(&format!("#[cfg(test)]\n{what}")).count();
        if out != 1 || all != out + double {
            on.push(format!("{name}: `{what}` is compiled in the tests"));
        }
    }
    for (name, what) in REFUSES {
        let text = source(name);
        let body = text.split_once(&format!("\n{what}")).and_then(|(_, rest)| rest.split_once("{\n")).map_or("", |(_, body)| body);
        if !body.trim_start().starts_with("if cfg!(test) {\n") {
            on.push(format!("{name}: `{what}` does not refuse in the tests"));
        }
    }
    assert!(on.is_empty(), "{}", on.join("\n"));
}

/// An app made by a test, after a whole turn of its logic: nothing of it is the person's.
#[test]
fn an_app_made_by_a_test_keeps_to_the_folder_of_the_test() {
    let mut app = super::app_with("system-off", &[]);
    app.logic_step(&egui::Context::default());
    assert!(!app.reminders_live() && app.old_agent.is_none());
    assert!(matches!(app.background, crate::remind::autostart::Switch::Record { autostart: false, starts: 0 }));
    let root = crate::testutil::root();
    assert!(root.starts_with(std::env::temp_dir()));
    assert!(app.prefs_file.as_ref().is_some_and(|file| file.starts_with(&root)));
    assert!(crate::prefs::prefs_path().starts_with(&root));
    let updater = std::fs::read_dir(&root).unwrap().flatten().find(|e| e.file_name().to_string_lossy().starts_with("updater-")).unwrap();
    assert!(updater.path().join("cache").join("window.lock").exists(), "the updater took its window lock somewhere else");
}
