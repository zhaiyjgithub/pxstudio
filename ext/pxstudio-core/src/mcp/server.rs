//! The HTTP transport (design §4.1, §4.2, §4.5): `tiny_http` on
//! `127.0.0.1:10110`, a pool of 8 worker threads, `POST /` and `POST /mcp`,
//! `Origin` and `Host` checks, a 4 MB body limit, start/stop and the state
//! the panel shows.
use std::{
    io::Read,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::Duration,
};

use nsh_core::prelude::*;
use tiny_http::{Header, Method, Request, Response, StatusCode};

use crate::error::{PxError, PxErrorCode};

use super::{
    audit::{self, Level, McpCall},
    notify,
    rpc::{self, Reply},
    stream,
};

/// PXTOOL's port.
pub const PORT: u16 = 10110;
/// Worker threads.
const WORKERS: usize = 8;
/// The largest request body, in bytes.
pub const MAX_BODY: usize = 4 * 1024 * 1024;

/// What the server is doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpState {
    Stopped { reason: Option<String> },
    Running { address: String },
}

/// [`McpState`] as TSX sees it.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct McpStatus {
    /// Whether the server is listening.
    pub running: bool,
    /// `http://127.0.0.1:<port>` while it runs, else empty.
    pub address: String,
    /// Why it is stopped, when it did not stop on request: `"portInUse"` or
    /// `"bindFailed"`; empty otherwise.
    pub reason_code: String,
    /// The system's description of the failure (English), for the details.
    pub reason: String,
}

impl McpState {
    pub fn status(&self) -> McpStatus {
        match self {
            McpState::Running { address } => McpStatus { running: true, address: address.clone(), ..Default::default() },
            McpState::Stopped { reason } => {
                let (code, text) = match reason {
                    Some(r) => match r.split_once(": ") {
                        Some((c @ ("portInUse" | "bindFailed"), text)) => (c.to_string(), text.to_string()),
                        _ => (String::new(), r.clone()),
                    },
                    None => (String::new(), String::new()),
                };
                McpStatus { reason_code: code, reason: text, ..Default::default() }
            }
        }
    }
}

/// A running server: the listener and its workers.
pub struct Server {
    port: u16,
    stop: Arc<AtomicBool>,
    workers: Vec<JoinHandle<()>>,
}

impl Server {
    /// Binds `127.0.0.1:port` (0 picks a free one) and starts the workers.
    /// Fails with `invalidState` when the port is taken or cannot be bound;
    /// the message is `portInUse: …` or `bindFailed: …`.
    pub fn bind(port: u16) -> Result<Server, PxError> {
        let http = tiny_http::Server::http(("127.0.0.1", port)).map_err(|e| {
            let in_use = e
                .downcast_ref::<std::io::Error>()
                .is_some_and(|io| io.kind() == std::io::ErrorKind::AddrInUse);
            let code = if in_use { "portInUse" } else { "bindFailed" };
            PxError::new(PxErrorCode::InvalidState, format!("{code}: 127.0.0.1:{port}: {e}"))
        })?;
        let port = http.server_addr().to_ip().map(|a| a.port()).unwrap_or(port);
        let http = Arc::new(http);
        let stop = Arc::new(AtomicBool::new(false));
        let workers = (0..WORKERS)
            .map(|i| {
                let http = http.clone();
                let stop = stop.clone();
                std::thread::Builder::new()
                    .name(format!("pxstudio-mcp-{i}"))
                    .spawn(move || work(&http, &stop))
                    .expect("spawn an MCP worker")
            })
            .collect();
        Ok(Server { port, stop, workers })
    }

    /// `http://127.0.0.1:<port>`.
    pub fn address(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// Stops accepting and waits for the workers; the port is free again
    /// when this returns.
    pub fn shutdown(self) {
        self.stop.store(true, Ordering::SeqCst);
        for w in self.workers {
            let _ = w.join();
        }
    }
}

fn work(http: &tiny_http::Server, stop: &AtomicBool) {
    while !stop.load(Ordering::SeqCst) {
        match http.recv_timeout(Duration::from_millis(100)) {
            Ok(Some(request)) => handle(request),
            Ok(None) => {}
            Err(_) => break,
        }
    }
}

// ---- one request ----

fn header(request: &Request, name: &str) -> Option<String> {
    request.headers().iter().find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name)).map(|h| h.value.as_str().to_string())
}

/// Whether `host` (`name` or `name:port`) is this machine: `127.0.0.1` or
/// `localhost`, any port.
fn local_host(host: &str) -> bool {
    let name = match host.rsplit_once(':') {
        Some((name, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => name,
        Some(_) => return false,
        None => host,
    };
    name.eq_ignore_ascii_case("localhost") || name == "127.0.0.1"
}

/// Whether the `Origin` header value is a page served from this machine.
fn local_origin(origin: &str) -> bool {
    let rest = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"));
    match rest {
        Some(authority) => !authority.contains(['/', '@', ' ']) && local_host(authority),
        None => false,
    }
}

/// The path without its query.
fn route(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or("")
}

fn json_header() -> Header {
    Header::from_bytes("Content-Type", "application/json").unwrap()
}

fn send(request: Request, status: u16, body: Option<String>, close: bool) {
    let mut response = match body {
        Some(body) => Response::from_string(body).with_header(json_header()),
        None => Response::from_string(String::new()),
    }
    .with_status_code(StatusCode(status));
    if status == 405 {
        response.add_header(Header::from_bytes("Allow", "POST").unwrap());
    }
    if close {
        response.add_header(Header::from_bytes("Connection", "close").unwrap());
    }
    let _ = request.respond(response);
}

fn refuse(request: Request, status: u16, code: i64, message: &str) {
    let body = serde_json::json!({ "jsonrpc": "2.0", "id": null, "error": { "code": code, "message": message } });
    send(request, status, Some(body.to_string()), true);
}

fn handle(mut request: Request) {
    // DNS rebinding: both the page's origin and the name it reached us by
    // must be this machine.
    let host_ok = header(&request, "Host").is_some_and(|h| local_host(&h));
    let origin_ok = header(&request, "Origin").is_none_or(|o| local_origin(&o));
    if !host_ok || !origin_ok {
        return refuse(request, 403, rpc::INVALID_REQUEST, "Forbidden: only this machine may use the server");
    }
    let path = route(request.url()).to_string();
    if path != "/" && path != "/mcp" {
        return send(request, 404, None, false);
    }
    if *request.method() != Method::Post {
        return send(request, 405, None, false);
    }
    let too_big = request.body_length().is_some_and(|n| n > MAX_BODY);
    if too_big {
        return refuse(request, 413, rpc::INVALID_REQUEST, "Request body too large");
    }
    let mut body = Vec::new();
    let read = request.as_reader().take(MAX_BODY as u64 + 1).read_to_end(&mut body);
    if read.is_err() {
        return send(request, 400, None, true);
    }
    if body.len() > MAX_BODY {
        return refuse(request, 413, rpc::INVALID_REQUEST, "Request body too large");
    }
    // `wait_capture` answers as an event stream when the client accepts one.
    if header(&request, "Accept").is_some_and(|a| a.contains("text/event-stream")) {
        if let Some(call) = stream::detect(&body) {
            return stream::serve(request, call);
        }
    }
    match rpc::handle_body(&body) {
        Reply::NoContent => send(request, 204, None, false),
        Reply::Json(status, value) => send(request, status, Some(value.to_string()), false),
    }
}

// ---- start, stop, state ----

struct Slot {
    state: McpState,
    server: Option<Server>,
}

static SLOT: Mutex<Slot> = Mutex::new(Slot { state: McpState::Stopped { reason: None }, server: None });

/// Starts the server on [`PORT`] (does nothing when it runs). On failure the
/// state becomes `Stopped` with the reason and an error is logged.
pub fn start() -> Result<(), PxError> {
    start_on(PORT)
}

/// [`start`] on `port` (0: any free port), for tests.
pub fn start_on(port: u16) -> Result<(), PxError> {
    let result = {
        let mut slot = SLOT.lock().unwrap();
        if slot.server.is_some() {
            return Ok(());
        }
        match Server::bind(port) {
            Ok(server) => {
                slot.state = McpState::Running { address: server.address() };
                slot.server = Some(server);
                Ok(())
            }
            Err(e) => {
                slot.state = McpState::Stopped { reason: Some(e.message.clone()) };
                Err(e)
            }
        }
    };
    match &result {
        Ok(()) => audit::note(Level::Info, "mcp server started"),
        Err(e) => audit::note(Level::Error, &format!("mcp server did not start: {}", e.message)),
    }
    notify();
    result
}

/// Stops the server (does nothing when it is stopped); the port is free when
/// this returns.
pub fn stop() {
    let server = {
        let mut slot = SLOT.lock().unwrap();
        slot.state = McpState::Stopped { reason: None };
        slot.server.take()
    };
    if let Some(server) = server {
        server.shutdown();
        audit::note(Level::Info, "mcp server stopped");
    }
    notify();
}

/// Stops and starts again on [`PORT`].
pub fn restart() -> Result<(), PxError> {
    stop();
    start()
}

/// What the server is doing.
pub fn state() -> McpState {
    SLOT.lock().unwrap().state.clone()
}

/// The last 50 calls, newest first.
pub fn recent_calls() -> Vec<McpCall> {
    audit::recent()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts() {
        for ok in ["127.0.0.1", "127.0.0.1:10110", "localhost", "LOCALHOST:80"] {
            assert!(local_host(ok), "{ok}");
        }
        for bad in ["", "evil.com", "evil.com:10110", "127.0.0.1.evil.com", "localhost.evil.com:1", "127.0.0.1:", "127.0.0.1:x", "[::1]:10110", "10.0.0.1"] {
            assert!(!local_host(bad), "{bad}");
        }
    }

    #[test]
    fn origins() {
        for ok in ["http://127.0.0.1", "http://localhost:3000", "https://localhost", "http://127.0.0.1:10110"] {
            assert!(local_origin(ok), "{ok}");
        }
        for bad in ["null", "http://evil.com", "http://localhost.evil.com", "http://127.0.0.1@evil.com", "http://127.0.0.1/x", "ftp://localhost", "localhost", "http://evil.com:127.0.0.1"] {
            assert!(!local_origin(bad), "{bad}");
        }
    }

    #[test]
    fn routes_ignore_the_query() {
        assert_eq!(route("/mcp?x=1"), "/mcp");
        assert_eq!(route("/"), "/");
    }

    #[test]
    fn status_of_the_states() {
        let s = McpState::Running { address: "http://127.0.0.1:1".into() }.status();
        assert!(s.running && s.address == "http://127.0.0.1:1" && s.reason_code.is_empty());
        let s = McpState::Stopped { reason: Some("portInUse: 127.0.0.1:10110: taken".into()) }.status();
        assert!(!s.running && s.reason_code == "portInUse" && s.reason == "127.0.0.1:10110: taken");
        let s = McpState::Stopped { reason: None }.status();
        assert_eq!(s, McpStatus::default());
    }
}
