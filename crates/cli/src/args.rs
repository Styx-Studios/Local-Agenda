//! Command-line parsing without a dependency: `--flag value value`, `--flag=value`, repeated
//! flags, and a few switches that take no value.

/// Flags that never take a value (so a file name after them stays positional).
const SWITCHES: &[&str] = &["json", "no-cache", "all-day", "include-done", "undo", "task", "tasks", "help", "version"];

#[derive(Debug, Default)]
pub struct Parsed {
    pub positional: Vec<String>,
    flags: Vec<(String, Vec<String>)>,
}

pub fn parse(args: &[String]) -> Parsed {
    let mut out = Parsed::default();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        i += 1;
        let Some(flag) = a.strip_prefix("--").filter(|f| !f.is_empty()) else {
            out.positional.push(a.clone());
            continue;
        };
        if let Some((name, value)) = flag.split_once('=') {
            out.flags.push((name.to_string(), vec![value.to_string()]));
            continue;
        }
        let mut values = Vec::new();
        if !SWITCHES.contains(&flag) {
            while i < args.len() && !args[i].starts_with("--") {
                values.push(args[i].clone());
                i += 1;
            }
        }
        out.flags.push((flag.to_string(), values));
    }
    out
}

impl Parsed {
    pub fn has(&self, name: &str) -> bool {
        self.flags.iter().any(|(n, _)| n == name)
    }

    /// Every value given for the flag, over all its repeats.
    pub fn values(&self, name: &str) -> Vec<String> {
        self.flags.iter().filter(|(n, _)| n == name).flat_map(|(_, v)| v.clone()).collect()
    }

    /// The last value given.
    pub fn one(&self, name: &str) -> Option<String> {
        self.values(name).pop()
    }
}
