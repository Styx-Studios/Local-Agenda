use super::{Component, Prop};

/// Parse iCalendar text into its top-level components (normally one `VCALENDAR`) and warnings.
/// Never fails: malformed lines are skipped with a warning, unterminated components are closed.
pub fn parse(text: &str) -> (Vec<Component>, Vec<String>) {
    let mut warnings = Vec::new();
    let mut done: Vec<Component> = Vec::new();
    let mut stack: Vec<Component> = Vec::new();
    for (n, line) in unfold(text).into_iter().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let Some(prop) = parse_line(&line) else {
            warnings.push(format!("line {}: not a content line, skipped", n + 1));
            continue;
        };
        match prop.name.as_str() {
            "BEGIN" => stack.push(Component::new(prop.value.trim())),
            "END" => close(&mut stack, &mut done, prop.value.trim(), &mut warnings),
            _ => match stack.last_mut() {
                Some(top) => top.props.push(prop),
                None => warnings.push(format!("line {}: property {} outside a component, skipped", n + 1, prop.name)),
            },
        }
    }
    while let Some(c) = stack.pop() {
        warnings.push(format!("{} is not terminated; closed at the end of the file", c.name));
        attach(&mut stack, &mut done, c);
    }
    (done, warnings)
}

fn close(stack: &mut Vec<Component>, done: &mut Vec<Component>, name: &str, warnings: &mut Vec<String>) {
    let Some(depth) = stack.iter().rposition(|c| c.name.eq_ignore_ascii_case(name)) else {
        warnings.push(format!("END:{name} without a BEGIN, ignored"));
        return;
    };
    while stack.len() > depth {
        let Some(c) = stack.pop() else { break };
        if stack.len() > depth {
            warnings.push(format!("{} closed implicitly by END:{name}", c.name));
        }
        attach(stack, done, c);
    }
}

fn attach(stack: &mut [Component], done: &mut Vec<Component>, c: Component) {
    match stack.last_mut() {
        Some(parent) => parent.children.push(c),
        None => done.push(c),
    }
}

/// Join folded lines (a line starting with a space or tab continues the previous one).
fn unfold(text: &str) -> Vec<String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut out: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        match (line.strip_prefix([' ', '\t']), out.last_mut()) {
            (Some(rest), Some(prev)) => prev.push_str(rest),
            _ => out.push(line.to_string()),
        }
    }
    out
}

/// `NAME[;PARAM=VALUE]*:VALUE`, honoring quoted parameter values.
fn parse_line(line: &str) -> Option<Prop> {
    let name_end = line.find([';', ':'])?;
    let name = line[..name_end].trim();
    if name.is_empty() || name.contains(char::is_whitespace) {
        return None;
    }
    let mut prop = Prop { name: name.to_ascii_uppercase(), ..Prop::default() };
    let mut rest = &line[name_end..];
    while let Some(after) = rest.strip_prefix(';') {
        let (param, tail) = split_param(after)?;
        let (k, v) = param.split_once('=').unwrap_or((param, ""));
        prop.params.push((k.trim().to_ascii_uppercase(), v.to_string()));
        rest = tail;
    }
    prop.value = rest.strip_prefix(':')?.to_string();
    Some(prop)
}

/// Cut one parameter off the front: stops at an unquoted `;` or `:`.
fn split_param(s: &str) -> Option<(&str, &str)> {
    let mut quoted = false;
    for (i, ch) in s.char_indices() {
        match ch {
            '"' => quoted = !quoted,
            ';' | ':' if !quoted => return Some((&s[..i], &s[i..])),
            _ => {}
        }
    }
    None
}
