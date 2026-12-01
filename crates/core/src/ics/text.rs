/// Escape a TEXT value (`\`, `;`, `,` and newlines).
pub fn escape_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c => out.push(c),
        }
    }
    out
}

/// Undo [`escape_text`]; an unknown escape keeps the escaped character.
pub fn unescape_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n' | 'N') => out.push('\n'),
            Some(c) => out.push(c),
            None => out.push('\\'),
        }
    }
    out
}

/// An RFC 5545 DURATION (`-PT15M`, `P1DT2H`, `P1W`) in seconds.
pub fn parse_duration_secs(s: &str) -> Option<i64> {
    let s = s.trim();
    let (sign, s) = match s.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, s.strip_prefix('+').unwrap_or(s)),
    };
    let s = s.strip_prefix('P')?;
    let (mut total, mut num, mut seen) = (0i64, String::new(), false);
    for ch in s.chars() {
        let unit = match ch {
            '0'..='9' => {
                num.push(ch);
                continue;
            }
            'T' => continue,
            'W' => 604_800,
            'D' => 86_400,
            'H' => 3_600,
            'M' => 60,
            'S' => 1,
            _ => return None,
        };
        total = total.checked_add(num.parse::<i64>().ok()?.checked_mul(unit)?)?;
        num.clear();
        seen = true;
    }
    (seen && num.is_empty()).then_some(sign * total)
}

/// A relative alarm trigger for `minutes_before` the start (`-PT15M`; negative means after).
pub fn format_trigger(minutes_before: i32) -> String {
    let sign = if minutes_before > 0 { "-" } else { "" };
    let m = minutes_before.unsigned_abs();
    if m == 0 {
        "PT0S".to_string()
    } else if m.is_multiple_of(1440) {
        format!("{sign}P{}D", m / 1440)
    } else if m.is_multiple_of(60) {
        format!("{sign}PT{}H", m / 60)
    } else {
        format!("{sign}PT{m}M")
    }
}
