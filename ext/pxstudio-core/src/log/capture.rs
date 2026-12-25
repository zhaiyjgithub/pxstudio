//! `capture started` and `capture ended` lines, so a capture's log can be
//! found (design §6.8): each carries the session and a per-session
//! `capture_index` that counts the captures started from the app or MCP.

use std::{collections::HashMap, sync::Mutex};

use serde_json::json;

use super::record::Level;
use crate::core::{CoreEvent, EventKind};

/// `DSV_MSG_END_COLLECT_WORK`: a capture finished or was stopped.
const MSG_END_COLLECT_WORK: i64 = 5006;

struct Running {
    session: i64,
    index: u64,
    stop_requested: bool,
}

#[derive(Default)]
struct State {
    next_index: HashMap<i64, u64>,
    running: Option<Running>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    f(STATE.lock().unwrap().get_or_insert_with(State::default))
}

/// A capture started in `session`.
pub fn started(session: i64, instant: bool) {
    let index = with(|s| {
        let next = s.next_index.entry(session).or_insert(0);
        *next += 1;
        let index = *next;
        s.running = Some(Running { session, index, stop_requested: false });
        index
    });
    super::event(
        Level::Info,
        "app",
        Some("capture"),
        "capture started",
        vec![("session".into(), json!(session)), ("capture_index".into(), json!(index)), ("instant".into(), json!(instant))],
    );
}

/// The user or a tool asked the running capture to stop.
pub fn stop_requested() {
    with(|s| {
        if let Some(r) = s.running.as_mut() {
            r.stop_requested = true;
        }
    });
}

/// Reads a core event (any thread): the end of the running capture.
pub fn core_event(event: &CoreEvent) {
    let reason = match event.kind {
        EventKind::CoreMessage if event.code == MSG_END_COLLECT_WORK => "completed",
        EventKind::SessionError => "error",
        _ => return,
    };
    let ended = with(|s| s.running.take());
    let Some(r) = ended else { return };
    let reason = if reason == "completed" && r.stop_requested { "stopped" } else { reason };
    let level = if reason == "error" { Level::Error } else { Level::Info };
    super::event(
        level,
        "app",
        Some("capture"),
        "capture ended",
        vec![
            ("session".into(), json!(r.session)),
            ("capture_index".into(), json!(r.index)),
            ("reason".into(), json!(reason)),
        ],
    );
}

/// The capture that was just announced did not start: it ends with the
/// reason `error`.
pub fn failed() {
    if let Some(r) = with(|s| s.running.take()) {
        super::event(
            Level::Warning,
            "app",
            Some("capture"),
            "capture ended",
            vec![
                ("session".into(), json!(r.session)),
                ("capture_index".into(), json!(r.index)),
                ("reason".into(), json!("error")),
            ],
        );
    }
}
