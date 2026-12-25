//! The one place MCP calls are recorded (design §3.6, §4.5): the in-memory
//! list of recent calls the panel shows. The structured logger is not in
//! this branch; at merge, [`record`] and [`note`] are where `log::event`
//! gets connected.
use std::{
    collections::VecDeque,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use nsh_core::prelude::*;
use serde_json::Value;

/// How many calls are kept.
pub const RECENT: usize = 50;
/// The longest arguments summary, in bytes.
pub const ARGS_MAX: usize = 256;

/// A finished `tools/call`, as the panel lists it.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct McpCall {
    /// When it finished, in milliseconds since the Unix epoch.
    pub time: f64,
    /// The tool's name.
    pub tool: String,
    /// Whether it succeeded.
    pub ok: bool,
    /// The `PxErrorCode` name when it failed, else empty.
    pub error_code: String,
    /// How long it took, in milliseconds.
    pub ms: f64,
    /// The arguments, as compact JSON cut to 256 bytes.
    pub args: String,
}

/// What [`record`] takes.
pub struct Call<'a> {
    pub tool: &'a str,
    pub ok: bool,
    pub error_code: Option<&'a str>,
    pub ms: u64,
    pub args: &'a Value,
}

static CALLS: Mutex<VecDeque<McpCall>> = Mutex::new(VecDeque::new());

/// The arguments as compact JSON, at most [`ARGS_MAX`] bytes (cut on a
/// character boundary and ended with `…`).
pub fn summarize_args(args: &Value) -> String {
    let text = if args.is_null() { String::new() } else { args.to_string() };
    if text.len() <= ARGS_MAX {
        return text;
    }
    let mut end = ARGS_MAX - '…'.len_utf8();
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}

/// Records one `tools/call`: keeps it in the recent list (the newest
/// [`RECENT`]). The single place a call is audited.
pub fn record(call: Call<'_>) {
    let time = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or(0.0);
    let entry = McpCall {
        time,
        tool: call.tool.to_string(),
        ok: call.ok,
        error_code: call.error_code.unwrap_or("").to_string(),
        ms: call.ms as f64,
        args: summarize_args(call.args),
    };
    {
        let mut calls = CALLS.lock().unwrap();
        calls.push_back(entry);
        while calls.len() > RECENT {
            calls.pop_front();
        }
    }
    super::notify();
}

/// The recent calls, newest first.
pub fn recent() -> Vec<McpCall> {
    CALLS.lock().unwrap().iter().rev().cloned().collect()
}

/// How serious a [`note`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Error,
    Info,
}

/// A line about the server itself (started, stopped, the port is in use,
/// a session was switched for a call). Until the logger is connected, errors
/// go to stderr.
pub fn note(level: Level, message: &str) {
    if level == Level::Error {
        eprintln!("pxstudio mcp: {message}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn short_args_are_kept_whole() {
        assert_eq!(summarize_args(&json!({"a": 1})), r#"{"a":1}"#);
        assert_eq!(summarize_args(&Value::Null), "");
    }

    #[test]
    fn long_args_are_cut_within_the_limit_on_a_character_boundary() {
        for text in ["x".repeat(1000), "通".repeat(400)] {
            let s = summarize_args(&json!({ "v": text }));
            assert!(s.len() <= ARGS_MAX, "{}", s.len());
            assert!(s.ends_with('…'));
        }
    }
}
