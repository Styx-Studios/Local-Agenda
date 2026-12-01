//! A small, tolerant RFC 5545 content-line parser and writer.
//!
//! The tree keeps every property exactly as read (name, parameters, raw value), so anything the
//! app does not model survives a read-modify-write untouched.

mod parse;
mod text;
mod write;

pub use parse::parse;
pub use text::{escape_text, format_trigger, parse_duration_secs, unescape_text};
pub use write::to_string;

/// One content line: `NAME;PARAM=VALUE:VALUE`. `value` is the raw (still escaped) text.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Prop {
    /// Upper-cased property name.
    pub name: String,
    /// Parameters as `(UPPER-NAME, raw value)`; quotes are kept in the raw value.
    pub params: Vec<(String, String)>,
    pub value: String,
}

impl Prop {
    pub fn new(name: &str, value: impl Into<String>) -> Self {
        Self { name: name.to_ascii_uppercase(), params: Vec::new(), value: value.into() }
    }

    pub fn with_param(mut self, name: &str, value: &str) -> Self {
        self.params.push((name.to_ascii_uppercase(), value.to_string()));
        self
    }

    /// A parameter's value without surrounding quotes.
    pub fn param(&self, name: &str) -> Option<&str> {
        self.params.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim_matches('"'))
    }
}

/// `BEGIN:NAME` ... `END:NAME` with its properties and nested components.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Component {
    /// Upper-cased component name (`VCALENDAR`, `VEVENT`, ...).
    pub name: String,
    pub props: Vec<Prop>,
    pub children: Vec<Component>,
}

impl Component {
    pub fn new(name: &str) -> Self {
        Self { name: name.to_ascii_uppercase(), ..Self::default() }
    }

    pub fn prop(&self, name: &str) -> Option<&Prop> {
        self.props.iter().find(|p| p.name.eq_ignore_ascii_case(name))
    }

    pub fn props_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Prop> {
        self.props.iter().filter(move |p| p.name.eq_ignore_ascii_case(name))
    }

    /// A TEXT property's unescaped value.
    pub fn text(&self, name: &str) -> Option<String> {
        self.prop(name).map(|p| unescape_text(&p.value))
    }

    /// Replace every property of this name by `prop` (kept at the position of the first one).
    pub fn set(&mut self, prop: Prop) {
        let at = self.props.iter().position(|p| p.name == prop.name);
        self.props.retain(|p| p.name != prop.name);
        let at = at.map_or(self.props.len(), |a| a.min(self.props.len()));
        self.props.insert(at, prop);
    }

    pub fn remove(&mut self, name: &str) {
        self.props.retain(|p| !p.name.eq_ignore_ascii_case(name));
    }

    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Component> {
        self.children.iter().filter(move |c| c.name.eq_ignore_ascii_case(name))
    }
}
