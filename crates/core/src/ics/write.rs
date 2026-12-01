use super::{Component, Prop};

/// Serialize a component with CRLF line ends and lines folded at 75 octets.
pub fn to_string(c: &Component) -> String {
    let mut out = String::new();
    write_component(c, &mut out);
    out
}

fn write_component(c: &Component, out: &mut String) {
    push_line(out, &format!("BEGIN:{}", c.name));
    for p in &c.props {
        push_line(out, &line_of(p));
    }
    for child in &c.children {
        write_component(child, out);
    }
    push_line(out, &format!("END:{}", c.name));
}

fn line_of(p: &Prop) -> String {
    let mut s = p.name.clone();
    for (k, v) in &p.params {
        s.push(';');
        s.push_str(k);
        if !v.is_empty() {
            s.push('=');
            s.push_str(v);
        }
    }
    s.push(':');
    s.push_str(&p.value);
    s
}

/// One logical line, folded: 75 octets on the first line, then a space plus up to 74 octets.
fn push_line(out: &mut String, line: &str) {
    let mut width = 0;
    for ch in line.chars() {
        if width + ch.len_utf8() > 75 {
            out.push_str("\r\n ");
            width = 1;
        }
        out.push(ch);
        width += ch.len_utf8();
    }
    out.push_str("\r\n");
}
