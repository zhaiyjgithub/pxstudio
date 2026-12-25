//! The streamed answer of `wait_capture` (design §4.2): when the client
//! accepts `text/event-stream`, the response is a server-sent event stream,
//! a `notifications/progress` event every second and then the result as
//! the JSON-RPC response.
//!
//! `tiny_http`'s plain streaming response holds small events back and does
//! not notice a client that left (`tests/mcp_sse.rs` pins that), so the
//! stream goes through `Request::upgrade`, which hands over the socket:
//! each event is written and flushed, and the first write after the client
//! left fails, which ends the wait within one interval.
use std::{
    io::Write,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError},
    },
    time::{Duration, Instant},
};
use serde_json::{Value, json};
use tiny_http::{Header, Request, Response, StatusCode};
use crate::api;
use super::{rpc, tools};
/// The tool that streams.
pub const STREAMED_TOOL: &str = "wait_capture";
/// Seconds between progress events.
const INTERVAL: Duration = Duration::from_secs(1);
/// A `tools/call` of [`STREAMED_TOOL`].
#[derive(Debug, Clone, PartialEq)]
pub struct StreamCall {
    /// The request's JSON-RPC id.
    pub id: Value,
    pub arguments: Option<Value>,
    /// What the notifications carry as `progressToken`: the request's
    /// `_meta.progressToken`, else its id.
    pub token: Value,
}
/// Whether `body` is one `tools/call` of `wait_capture` (a request with an
/// id; batches and notifications answer as plain JSON).
pub fn detect(body: &[u8]) -> Option<StreamCall> {
    let v: Value = serde_json::from_slice(body).ok()?;
    let object = v.as_object()?;
    if object.get("method")?.as_str()? != "tools/call" {
        return None;
    }
    let id = object.get("id").filter(|id| id.is_string() || id.is_number())?.clone();
    let params = object.get("params")?;
    if params.get("name")?.as_str()? != STREAMED_TOOL {
        return None;
    }
    let token = params
        .get("_meta")
        .and_then(|m| m.get("progressToken"))
        .filter(|t| t.is_string() || t.is_number())
        .cloned()
        .unwrap_or_else(|| id.clone());
    Some(StreamCall { id, arguments: params.get("arguments").cloned(), token })
}
/// One server-sent event with `data` on a single line.
pub fn event(data: &Value) -> String {
    format!("data: {data}\n\n")
}
/// The `notifications/progress` event after `seconds` of waiting.
pub fn progress_event(token: &Value, seconds: u64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": "notifications/progress",
        "params": { "progressToken": token, "progress": seconds, "message": message },
    })
}
fn headers() -> Vec<Header> {
    vec![
        Header::from_bytes("Content-Type", "text/event-stream").unwrap(),
        Header::from_bytes("Cache-Control", "no-cache").unwrap(),
    ]
}
/// What the progress event says about the capture.
fn describe() -> String {
    match futures_executor::block_on(api::capture_status()) {
        Ok(s) => format!("capture {}: {:.0}%", super::tools::util::state_name(s.state), s.progress * 100.0),
        Err(e) => format!("capture status unavailable: {}", e.code.name()),
    }
}
/// Answers `request` as an event stream; returns when the result is sent
/// or the client has left (the call is then cancelled).
pub fn serve(request: Request, call: StreamCall) {
    let head = Response::new(StatusCode(200), headers(), std::io::empty(), Some(0), None);
    let mut out = request.upgrade("sse", head);
    let cancel = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel();
    {
        let (cancel, arguments) = (cancel.clone(), call.arguments.clone());
        std::thread::Builder::new()
            .name("pxstudio-mcp-wait".into())
            .spawn(move || {
                let outcome = rpc::run_tool_call(tools::registry(), STREAMED_TOOL, arguments.as_ref(), cancel);
                let _ = tx.send(outcome.result);
            })
            .expect("spawn the wait thread");
    }
    let started = Instant::now();
    loop {
        let (text, done) = match rx.recv_timeout(INTERVAL) {
            Ok(result) => (event(&json!({ "jsonrpc": "2.0", "id": call.id, "result": result })), true),
            Err(RecvTimeoutError::Timeout) => {
                (event(&progress_event(&call.token, started.elapsed().as_secs(), &describe())), false)
            }
            Err(RecvTimeoutError::Disconnected) => (
                event(&json!({ "jsonrpc": "2.0", "id": call.id, "error": { "code": -32603, "message": "the tool failed" } })),
                true,
            ),
        };
        let written = out.write_all(text.as_bytes()).and_then(|_| out.flush());
        if written.is_err() {
            // The client left: the wait ends at its next check.
            cancel.store(true, Ordering::SeqCst);
            return;
        }
        if done {
            return;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn body(v: Value) -> Vec<u8> {
        v.to_string().into_bytes()
    }
    #[test]
    fn only_a_wait_capture_request_streams() {
        let call = json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": "wait_capture", "arguments": { "timeoutSeconds": 5 } } });
        let c = detect(&body(call)).unwrap();
        assert_eq!((c.id.clone(), c.token.clone()), (json!(7), json!(7)));
        assert_eq!(c.arguments, Some(json!({ "timeoutSeconds": 5 })));
        let with_token = json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": "wait_capture", "_meta": { "progressToken": "p1" } } });
        assert_eq!(detect(&body(with_token)).unwrap().token, json!("p1"));
        for other in [
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "get_devices" } }),
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
            json!({ "jsonrpc": "2.0", "method": "tools/call", "params": { "name": "wait_capture" } }),
            json!([{ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "wait_capture" } }]),
        ] {
            assert!(detect(&body(other.clone())).is_none(), "{other}");
        }
        assert!(detect(b"{not json").is_none());
    }
    #[test]
    fn events_are_one_line_each() {
        let e = event(&progress_event(&json!("p"), 3, "capture recording: 40%"));
        assert!(e.starts_with("data: {") && e.ends_with("}\n\n"), "{e}");
        assert_eq!(e.matches('\n').count(), 2);
        let v: Value = serde_json::from_str(e.trim_start_matches("data: ").trim()).unwrap();
        assert_eq!(v["method"], "notifications/progress");
        assert_eq!(v["params"]["progress"], 3);
    }
}
