//! The `Mcp` module TSX imports: the server's state and recent calls as
//! signals, and the methods that start, stop and restart it (design §4.5).
use futures_channel::oneshot;
use futures_util::StreamExt;
use nsh_core::prelude::*;

use crate::error::PxError;

use super::{McpCall, McpStatus, server, subscribe};

/// Whether this surface's signal task runs.
#[derive(Clone, Default, PartialEq)]
struct Watching(bool);

/// Writes the signals now and whenever the server changes, once.
fn watch() {
    let started = global::<Watching>();
    if started.with_untracked(|w| w.0) {
        return;
    }
    started.update(|w| w.0 = true);
    let mut changes = subscribe();
    Owner::detached().run(|| {
        spawn(async move {
            // From the task, not from here: this runs in a component body.
            publish();
            while changes.next().await.is_some() {
                while changes.try_recv().is_ok() {}
                publish();
            }
        });
    });
}

fn publish() {
    let status = server::state().status();
    global::<McpStatus>().update(|s| {
        if *s != status {
            *s = status;
        }
    });
    let calls = server::recent_calls();
    global::<Vec<McpCall>>().update(|c| {
        if *c != calls {
            *c = calls;
        }
    });
}

/// Runs `f` on a helper thread (stopping waits for the workers) and
/// resolves with its result, so the engine thread never blocks.
async fn off_thread<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> Option<R> {
    let (tx, rx) = oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.await.ok()
}

/// Starts the server once, when the app starts. The headless runner of `nsh test`
/// does not: every test process would fight for the one port (and log its
/// failure), and the panel tests use fixtures.
pub fn autostart() {
    if crate::log::is_test_runner() {
        return;
    }
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let _ = server::start();
    });
}

/// The MCP server inside the app.
#[module]
pub struct Mcp;

#[module]
impl Mcp {
    /// Whether the server listens and where, or why it does not.
    pub fn state(_cx: &mut ModuleCx) -> Signal<McpStatus> {
        watch();
        global::<McpStatus>()
    }

    /// The last 50 `tools/call`s, newest first.
    pub fn recent_calls(_cx: &mut ModuleCx) -> Signal<Vec<McpCall>> {
        watch();
        global::<Vec<McpCall>>()
    }

    /// Starts the server. Rejects with `invalidState` when the port is in
    /// use (`state` then says why).
    pub async fn start() -> Result<(), JsError> {
        watch();
        Ok(off_thread(server::start).await.unwrap_or_else(|| Err(internal()))?)
    }

    /// Stops the server.
    pub async fn stop() -> Result<(), JsError> {
        watch();
        off_thread(server::stop).await;
        Ok(())
    }

    /// Stops the server and starts it again.
    pub async fn restart() -> Result<(), JsError> {
        watch();
        Ok(off_thread(server::restart).await.unwrap_or_else(|| Err(internal()))?)
    }
}

fn internal() -> PxError {
    PxError::new(crate::error::PxErrorCode::InternalError, "the server thread ended unexpectedly")
}
