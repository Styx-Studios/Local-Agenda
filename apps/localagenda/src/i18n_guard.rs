//! Guard of the interface catalogs: every string the code looks up (`tl!("...")`, `tr_fmt("...", ..)`)
//! has a Brazilian Portuguese and a Spanish row, and no catalog keeps a row the code no longer uses.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("i18n_guard.rs") {
            out.push(path);
        }
    }
}

/// The string literals that follow `needle` (after optional whitespace) in `text`.
fn literals_after(text: &str, needle: &str, found: &mut BTreeSet<String>) {
    for (at, _) in text.match_indices(needle) {
        let rest = text[at + needle.len()..].trim_start();
        let Some(body) = rest.strip_prefix('"') else { continue };
        let mut end = 0;
        let bytes = body.as_bytes();
        while end < bytes.len() && bytes[end] != b'"' {
            end += if bytes[end] == b'\\' { 2 } else { 1 };
        }
        found.insert(body[..end.min(body.len())].to_string());
    }
}

fn used_strings() -> BTreeSet<String> {
    let mut files = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    let mut found = BTreeSet::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        for needle in ["tl!(", "tr_fmt("] {
            literals_after(&text, needle, &mut found);
        }
    }
    // The message of a window that never opens: `craft-platform` has the words.
    let words = std::cell::RefCell::new(found);
    let _ = craft_platform::graphics::FailureText::default().translated(|source| {
        words.borrow_mut().insert(source.to_string());
        String::new()
    });
    words.into_inner()
}

fn catalog_sources(code: &str) -> BTreeSet<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../i18n/locales/{code}/localagenda.tsv"));
    let text = std::fs::read_to_string(path).unwrap_or_default();
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with('@'))
        .filter_map(|l| l.split('\t').nth(1))
        .map(str::to_string)
        .filter(|s| !s.is_empty())
        .collect()
}

#[test]
fn every_string_in_the_code_has_a_portuguese_and_a_spanish_row() {
    let used = used_strings();
    assert!(used.len() > 100, "the scan found only {} strings", used.len());
    for code in ["pt-br", "es"] {
        let rows = catalog_sources(code);
        let missing: Vec<&String> = used.iter().filter(|s| !rows.contains(*s)).collect();
        assert!(missing.is_empty(), "no {code} row for: {missing:#?}");
    }
}

#[test]
fn no_catalog_keeps_a_row_the_code_does_not_use() {
    let used = used_strings();
    for code in ["pt-br", "es", "ja"] {
        let stale: Vec<String> = catalog_sources(code).into_iter().filter(|s| !used.contains(s)).collect();
        assert!(stale.is_empty(), "{code} has rows nothing uses: {stale:#?}");
    }
}
