//! The MCP server (design §4): an HTTP transport (`server`), JSON-RPC 2.0
//! and the MCP methods (`rpc`), the tools (`tools`) and the record of recent
//! calls (`audit`). It calls the same `api` functions the UI does, so agents
//! and the UI share one session; it never touches NSH. `exports::Mcp` shows
//! its state to TSX.
use std::sync::Mutex;

use futures_channel::mpsc;

pub mod audit;
pub mod exports;
pub mod prompts;
pub mod jobs;
pub mod rpc;
pub mod server;
pub mod stream;
pub mod tools;

pub use audit::McpCall;
pub use exports::autostart;
pub use server::{McpState, McpStatus, PORT, Server, recent_calls, restart, start, start_on, state, stop};

static LISTENERS: Mutex<Vec<mpsc::UnboundedSender<()>>> = Mutex::new(Vec::new());

/// A channel that gets a message whenever the server's state or the list of
/// recent calls changes (the NSH side turns it into signals).
pub fn subscribe() -> mpsc::UnboundedReceiver<()> {
    let (tx, rx) = mpsc::unbounded();
    LISTENERS.lock().unwrap().push(tx);
    rx
}

/// Tells the listeners something changed.
pub(crate) fn notify() {
    LISTENERS.lock().unwrap().retain(|tx| tx.unbounded_send(()).is_ok());
}
