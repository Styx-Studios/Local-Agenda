//! The MCP server: [`craft_mcp::Server`] over stdio in front of the shared operations
//! (`localagenda-ops`). No network. Writes only reach calendars the session may write; every write
//! is marked with the session's origin; cancelling goes to the trash.

use craft_mcp::{Handler, ServerInfo, ToolResult};
use serde_json::{Value, json};

use crate::session::Session;

pub struct Agenda {
    pub session: Session,
}

impl Handler for Agenda {
    fn server_info(&self) -> ServerInfo {
        ServerInfo { name: "localagenda", title: "Local Agenda", version: env!("CARGO_PKG_VERSION") }
    }

    fn instructions(&self) -> String {
        let write = self.session.entries.iter().filter(|e| e.can_write()).count();
        format!(
            "Local Agenda: calendars are folders of .ics files. {} calendar(s) open, {write} writable; times are in {} unless they carry an offset. \
             Changes you make are marked as made by `{}` and cancelling only moves to a trash folder. Item ids come from the list tools.",
            self.session.entries.len(),
            self.session.zone.name(),
            self.session.origin.as_deref().unwrap_or("mcp")
        )
    }

    fn tools(&self) -> Vec<Value> {
        localagenda_ops::tools()
            .into_iter()
            .map(|t| {
                json!({
                    "name": t.name, "title": t.name.replace('_', " "), "description": t.about,
                    "inputSchema": t.input_schema(),
                    "annotations": {"readOnlyHint": t.read_only, "destructiveHint": false, "openWorldHint": false},
                })
            })
            .collect()
    }

    fn call_tool(&mut self, name: &str, arguments: &Value) -> ToolResult {
        match localagenda_ops::call(&self.session, name, arguments) {
            Ok(v) => ToolResult::json(&v),
            Err(e) => ToolResult::error(e),
        }
    }
}
