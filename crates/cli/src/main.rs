#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]
//! `localagenda-cli`: list, add, import, export and conflicts over calendar folders, and an MCP
//! server (`mcp`) over stdio for AI assistants. No network, no account.

mod args;
mod commands;
mod json;
mod mcp;
mod ops;
mod session;

const HELP: &str = "\
localagenda-cli - calendars as folders of .ics files, for people and AI assistants

USAGE:
  localagenda-cli list      --calendar <dir>... [--from DATE] [--to DATE] [--tasks [--include-done]] [--json]
  localagenda-cli add       --calendar <dir> --title T --start WHEN [--end WHEN] [--all-day] [--location L]
                            [--notes N] [--rrule R] [--remind MIN]... [--task --due WHEN] [--origin NAME] [--json]
  localagenda-cli import    <file.ics> --calendar <dir> [--origin NAME]
  localagenda-cli export    --calendar <dir> [--out file.ics]
  localagenda-cli conflicts --calendar <dir>... [--json]
  localagenda-cli mcp       --calendar <dir>... [--write <dir>...] [--origin NAME]

A calendar is a folder with one .ics file per event or task and a calendar.json.
WHEN is a date (2026-12-31) or a time (2026-12-31T14:30, or with Z/offset). Times without an
offset use the TZ environment variable (UTC when it is unset).

mcp speaks the Model Context Protocol on stdin/stdout. Every --calendar may be changed unless
--write is given: then only the folders listed there may. Changes carry X-LOCALAGENDA-ORIGEM
(default `mcp`, or --origin) and cancelling moves to the calendar's .lixeira folder.

OTHER OPTIONS:
  --cache <dir>   where the local index lives (default: the user's cache folder)
  --no-cache      do not use or write an index
  -h, --help      print this help
      --version   print the version
";

fn run(args: &[String]) -> Result<(), String> {
    let Some(cmd) = args.first().map(String::as_str) else {
        print!("{HELP}");
        return Ok(());
    };
    if matches!(cmd, "-h" | "--help" | "help") {
        print!("{HELP}");
        return Ok(());
    }
    if cmd == "--version" || cmd == "version" {
        println!("localagenda-cli {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let p = args::parse(&args[1..]);
    if p.has("help") {
        print!("{HELP}");
        return Ok(());
    }
    match cmd {
        "list" => commands::list(&p),
        "add" => commands::add(&p),
        "import" => commands::import(&p),
        "export" => commands::export(&p),
        "conflicts" => commands::conflicts(&p),
        "mcp" => run_mcp(&p),
        other => Err(format!("unknown command `{other}`; try --help")),
    }
}

fn run_mcp(p: &args::Parsed) -> Result<(), String> {
    let session = commands::session(p, Some("mcp"))?;
    for e in &session.entries {
        eprintln!("localagenda-cli mcp: {} ({}){}", e.cal.info().name, e.cal.dir().display(), if e.can_write() { "" } else { " read-only" });
    }
    eprintln!("localagenda-cli mcp: {}", commands::zone_note());
    let mut server = craft_mcp::Server::new(mcp::Agenda { session });
    server.serve(std::io::stdin().lock(), std::io::stdout().lock()).map_err(|e| e.to_string())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = run(&args) {
        eprintln!("localagenda-cli: {e}");
        std::process::exit(1);
    }
}
