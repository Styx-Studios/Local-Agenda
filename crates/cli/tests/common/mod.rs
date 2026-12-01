#![allow(dead_code)]

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

pub const BIN: &str = env!("CARGO_BIN_EXE_localagenda-cli");

/// A one-shot command with a fixed zone; the cache always goes to `cache` (a temporary folder),
/// never to the user's real one.
pub fn command(cache: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(BIN);
    c.args(args).arg("--cache").arg(cache).env("TZ", "America/Sao_Paulo");
    c
}

pub struct Mcp {
    child: Child,
    stdin: Option<ChildStdin>,
    out: BufReader<ChildStdout>,
    next: u64,
}

impl Mcp {
    /// `args` follow `mcp`; the cache always goes to `cache` (a temporary folder).
    pub fn start(cache: &Path, args: &[&str]) -> Mcp {
        let mut child = Command::new(BIN)
            .arg("mcp")
            .args(args)
            .arg("--cache")
            .arg(cache)
            .env("TZ", "America/Sao_Paulo")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("start the server");
        let stdin = child.stdin.take();
        let out = BufReader::new(child.stdout.take().expect("stdout"));
        let mut m = Mcp { child, stdin, out, next: 1 };
        let init =
            m.request("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "0"}}));
        assert_eq!(init["result"]["serverInfo"]["name"], "localagenda");
        m.notify("notifications/initialized");
        m
    }

    fn send(&mut self, v: &Value) {
        let stdin = self.stdin.as_mut().expect("stdin open");
        writeln!(stdin, "{v}").expect("write");
        stdin.flush().expect("flush");
    }

    fn notify(&mut self, method: &str) {
        self.send(&json!({"jsonrpc": "2.0", "method": method}));
    }

    pub fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        let mut line = String::new();
        self.out.read_line(&mut line).expect("read a reply");
        let v: Value = serde_json::from_str(&line).expect("a JSON reply");
        assert_eq!(v["id"], id);
        v
    }

    /// Call a tool; returns `(is_error, parsed JSON or the text)`.
    pub fn tool(&mut self, name: &str, args: Value) -> (bool, Value) {
        let r = self.request("tools/call", json!({"name": name, "arguments": args}));
        let text = r["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string();
        let is_error = r["result"]["isError"].as_bool().unwrap_or(true);
        (is_error, serde_json::from_str(&text).unwrap_or(Value::String(text)))
    }

    /// A tool that must succeed.
    pub fn ok(&mut self, name: &str, args: Value) -> Value {
        let (err, v) = self.tool(name, args);
        assert!(!err, "{name} failed: {v}");
        v
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        self.stdin.take();
        let _ = self.child.wait();
    }
}
