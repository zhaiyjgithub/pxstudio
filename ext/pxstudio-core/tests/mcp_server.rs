//! The MCP server's HTTP skeleton over real sockets (`std::net::TcpStream`):
//! `initialize`, `ping`, `tools/list`, notifications (204), the paths and
//! methods, the `Origin` and `Host` checks (403), the body limit (413), a
//! port that is taken (the start fails, the state is `Stopped`) and a
//! restart. `tools/list` is the 17 PXTOOL tools (`tests/mcp_tools.rs` checks them).
//!
//! The server needs no device here; the core is not started.
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::Mutex,
    time::Duration,
};

use pxstudio_core::{
    error::PxErrorCode,
    mcp::{self, McpState, Server},
};
use serde_json::{Value, json};

/// The global start/stop functions are one per process: tests that use
/// them take turns.
static GLOBAL: Mutex<()> = Mutex::new(());

struct Reply {
    status: u16,
    headers: String,
    body: String,
}

/// The body of a chunked response.
fn unchunk(mut rest: &str) -> String {
    let mut out = String::new();
    while let Some((size, after)) = rest.split_once("\r\n") {
        let size = usize::from_str_radix(size.trim(), 16).expect("a chunk size");
        if size == 0 {
            break;
        }
        out.push_str(&after[..size]);
        rest = &after[size + 2..];
    }
    out
}
/// Sends `raw` and reads the reply until the server closes the connection or
/// the body is complete.
fn exchange(port: u16, raw: &[u8]) -> Reply {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    stream.write_all(raw).expect("write");
    let mut data = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = stream.read(&mut buf).unwrap_or(0);
        data.extend_from_slice(&buf[..n]);
        let text = String::from_utf8_lossy(&data).into_owned();
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let length = head
                .lines()
                .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap()));
            // tiny_http sends large bodies (over 32 KB, e.g. `tools/list`) chunked.
            let chunked = head.to_ascii_lowercase().contains("transfer-encoding: chunked");
            if chunked && (n == 0 || body.ends_with("0\r\n\r\n")) {
                let status = head.split_whitespace().nth(1).unwrap().parse().unwrap();
                return Reply { status, headers: head.to_string(), body: dechunk(body) };
            }
            if !chunked && (n == 0 || length.is_some_and(|l| body.len() >= l)) {
                let status = head.split_whitespace().nth(1).unwrap().parse().unwrap();
                let body = if chunked { unchunk(body) } else { body.to_string() };
                return Reply { status, headers: head.to_string(), body };
            }
        }
        if n == 0 {
            panic!("the connection closed without a reply: {text:?}");
        }
    }
}

/// The body of a chunked reply: each chunk is `<hex size>\r\n<data>\r\n`, the last has size 0.
fn dechunk(mut rest: &str) -> String {
    let mut out = String::new();
    while let Some((size, after)) = rest.split_once("\r\n") {
        let size = usize::from_str_radix(size.split(';').next().unwrap().trim(), 16).expect("chunk size");
        if size == 0 {
            break;
        }
        out.push_str(&after[..size]);
        rest = &after[size + 2..];
    }
    out
}
fn post(port: u16, path: &str, extra: &str, body: &str) -> Reply {
    let raw = format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{extra}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    exchange(port, raw.as_bytes())
}

fn rpc(port: u16, method: &str, params: Value) -> Value {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
    let reply = post(port, "/mcp", "", &body.to_string());
    assert_eq!(reply.status, 200, "{}", reply.body);
    serde_json::from_str(&reply.body).unwrap()
}

fn server() -> Server {
    Server::bind(0).expect("bind a free port")
}

fn port_of(s: &Server) -> u16 {
    s.address().rsplit(':').next().unwrap().parse().unwrap()
}

#[test]
fn initialize_ping_and_lists() {
    let s = server();
    let port = port_of(&s);
    let r = rpc(port, "initialize", json!({ "protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } }));
    assert_eq!(r["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(r["result"]["serverInfo"]["name"], "pxstudio");
    assert!(r["result"]["capabilities"]["tools"].is_object());
    assert!(r["result"]["capabilities"]["prompts"].is_object());
    assert_eq!(rpc(port, "ping", Value::Null)["result"], json!({}));
    let listed = rpc(port, "tools/list", Value::Null)["result"]["tools"].clone();
    let names: Vec<&str> = listed.as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert!(names.len() >= 17 + 6 && names.contains(&"query_log"), "the PXTOOL tools, then the others");
    assert_eq!(rpc(port, "prompts/list", Value::Null)["result"]["prompts"].as_array().unwrap().len(), 3);
    let got = rpc(port, "prompts/get", json!({ "name": "check_signal_quality" }));
    assert_eq!(got["result"]["messages"][0]["role"], "user");
    let missing = rpc(port, "prompts/get", json!({ "name": "check_protocol_errors" }));
    assert_eq!(missing["error"]["code"], -32602);
    assert_eq!(rpc(port, "nope", Value::Null)["error"]["code"], -32601);
    let r = rpc(port, "tools/call", json!({ "name": "missing", "arguments": {} }));
    assert_eq!(r["result"]["isError"], true);
    assert_eq!(r["result"]["structuredContent"]["code"], "invalidRequest");
    s.shutdown();
}

#[test]
fn notifications_get_204_and_both_paths_work() {
    let s = server();
    let port = port_of(&s);
    let note = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string();
    let r = post(port, "/", "", &note);
    assert_eq!((r.status, r.body.as_str()), (204, ""));
    let r = post(port, "/mcp", "", &note);
    assert_eq!(r.status, 204);
    let ping = json!({ "jsonrpc": "2.0", "id": "x", "method": "ping" }).to_string();
    for path in ["/", "/mcp", "/mcp?a=1"] {
        let r = post(port, path, "", &ping);
        assert_eq!(r.status, 200, "{path}");
        assert!(r.headers.to_ascii_lowercase().contains("application/json"));
        assert_eq!(serde_json::from_str::<Value>(&r.body).unwrap()["id"], "x");
    }
    // Not JSON: a JSON-RPC parse error with HTTP 400.
    let r = post(port, "/mcp", "", "{nope");
    assert_eq!(r.status, 400);
    assert_eq!(serde_json::from_str::<Value>(&r.body).unwrap()["error"]["code"], -32700);
    s.shutdown();
}

#[test]
fn other_methods_get_405_and_other_paths_404() {
    let s = server();
    let port = port_of(&s);
    for method in ["GET", "PUT", "DELETE", "OPTIONS"] {
        let raw = format!("{method} /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: 0\r\n\r\n");
        let r = exchange(port, raw.as_bytes());
        assert_eq!(r.status, 405, "{method}");
        assert!(r.headers.contains("Allow: POST"), "{}", r.headers);
    }
    let r = post(port, "/index.html", "", "{}");
    assert_eq!(r.status, 404);
    s.shutdown();
}

#[test]
fn foreign_origin_and_forged_host_get_403() {
    let s = server();
    let port = port_of(&s);
    let ping = json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }).to_string();
    for origin in ["http://evil.com", "https://example.org:443", "null", "http://localhost.evil.com", "http://127.0.0.1@evil.com"] {
        let r = post(port, "/mcp", &format!("Origin: {origin}\r\n"), &ping);
        assert_eq!(r.status, 403, "{origin}");
    }
    // Local pages and clients without an Origin are served.
    for origin in ["http://127.0.0.1:3000", "http://localhost", "https://localhost:8443"] {
        let r = post(port, "/mcp", &format!("Origin: {origin}\r\n"), &ping);
        assert_eq!(r.status, 200, "{origin}");
    }
    assert_eq!(post(port, "/mcp", "", &ping).status, 200);
    // A forged Host (DNS rebinding), with or without a local Origin.
    for host in ["evil.com", "evil.com:10110", "127.0.0.1.evil.com", "[::1]:1"] {
        let raw = format!(
            "POST /mcp HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{ping}",
            ping.len()
        );
        assert_eq!(exchange(port, raw.as_bytes()).status, 403, "{host}");
    }
    // The 403 is not an answer to a request that carries a body to be read: the server stays usable.
    assert_eq!(post(port, "/mcp", "", &ping).status, 200);
    s.shutdown();
}

#[test]
fn oversized_bodies_get_413() {
    let s = server();
    let port = port_of(&s);
    // Declared too large: refused from the headers, the body is not sent.
    let raw = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        4 * 1024 * 1024 + 1
    );
    assert_eq!(exchange(port, raw.as_bytes()).status, 413);
    // A body just under the limit is read (and is not JSON-RPC).
    let big = format!("[{}]", " ".repeat(4 * 1024 * 1024 - 2));
    let r = post(port, "/mcp", "", &big);
    assert_eq!(r.status, 400, "{}", r.body);
    // The server is still up.
    let ping = json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }).to_string();
    assert_eq!(post(port, "/mcp", "", &ping).status, 200);
    s.shutdown();
}

#[test]
fn port_in_use_fails_the_start_and_restart_works() {
    let _turn = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
    mcp::stop();
    // Another listener holds the port.
    let squatter = TcpListener::bind("127.0.0.1:0").unwrap();
    let taken = squatter.local_addr().unwrap().port();
    let e = mcp::start_on(taken).unwrap_err();
    assert_eq!(e.code, PxErrorCode::InvalidState);
    assert!(e.message.starts_with("portInUse: "), "{}", e.message);
    match mcp::state() {
        McpState::Stopped { reason: Some(r) } => assert!(r.contains(&taken.to_string()), "{r}"),
        other => panic!("{other:?}"),
    }
    let status = mcp::state().status();
    assert!(!status.running && status.reason_code == "portInUse" && status.address.is_empty(), "{status:?}");
    assert!(TcpStream::connect(("127.0.0.1", taken)).is_ok(), "the squatter is still the one listening");
    // Once the port is free it starts, and the state says where.
    drop(squatter);
    mcp::start_on(taken).unwrap();
    let McpState::Running { address } = mcp::state() else { panic!("not running") };
    assert_eq!(address, format!("http://127.0.0.1:{taken}"));
    assert_eq!(rpc(taken, "ping", Value::Null)["result"], json!({}));
    // Starting twice is not an error.
    mcp::start_on(taken).unwrap();
    // Stop: the port is closed and the state is Stopped without a reason.
    mcp::stop();
    assert_eq!(mcp::state(), McpState::Stopped { reason: None });
    assert!(TcpStream::connect(("127.0.0.1", taken)).is_err());
    // Start again on the same port: it answers once more.
    mcp::start_on(taken).unwrap();
    assert_eq!(rpc(taken, "ping", Value::Null)["result"], json!({}));
    mcp::stop();
    assert!(TcpStream::connect(("127.0.0.1", taken)).is_err());
}

// ---- the session choice, on the demo device ----

fn session_schema() -> Value {
    json!({ "type": "object", "properties": { "session_id": { "type": "integer" } } })
}

fn session_handler(_args: pxstudio_core::mcp::tools::Args) -> futures_util::future::BoxFuture<'static, Result<Value, pxstudio_core::error::PxError>> {
    Box::pin(async move {
        let active = pxstudio_core::api::sessions().await?.into_iter().find(|s| s.active).map(|s| s.id);
        Ok(json!({ "active": active }))
    })
}

#[test]
fn a_session_id_switches_the_session_like_a_tab() {
    use pxstudio_core::{api, mcp::tools::{Tool, call}};
    let tools = [
        Tool { name: "which", description: "", schema: session_schema, session: true, handler: session_handler },
        Tool { name: "plain", description: "", schema: session_schema, session: false, handler: session_handler },
    ];
    let active_of = |outcome: &pxstudio_core::mcp::tools::Outcome| outcome.result["structuredContent"]["active"].as_i64().unwrap() as i32;
    futures_executor::block_on(async {
        let first = api::sessions().await.unwrap().into_iter().find(|s| s.active).unwrap().id;
        let (second, _) = api::create_session(String::new()).await.unwrap();
        assert_ne!(first, second);
        // The new session is the active one; no `session_id` keeps it.
        assert_eq!(active_of(&std::thread::scope(|s| s.spawn(|| call(&tools, "which", None)).join().unwrap())), second);
        // Asking for the first activates it, as a click on its tab does.
        let outcome = std::thread::scope(|s| s.spawn(|| call(&tools, "which", Some(&json!({ "session_id": first })))).join().unwrap());
        assert_eq!(outcome.error_code, None, "{}", outcome.result);
        assert_eq!(active_of(&outcome), first);
        assert!(api::sessions().await.unwrap().iter().any(|s| s.id == first && s.active));
        // A tool that does not take one ignores it.
        let outcome = std::thread::scope(|s| s.spawn(|| call(&tools, "plain", Some(&json!({ "session_id": second })))).join().unwrap());
        assert_eq!(active_of(&outcome), first);
        // An id that is not open is refused and changes nothing.
        let outcome = std::thread::scope(|s| s.spawn(|| call(&tools, "which", Some(&json!({ "session_id": 9999 })))).join().unwrap());
        assert_eq!(outcome.error_code, Some("invalidRequest"));
        assert!(api::sessions().await.unwrap().iter().any(|s| s.id == first && s.active));
        // So is one that is not an integer.
        let outcome = std::thread::scope(|s| s.spawn(|| call(&tools, "which", Some(&json!({ "session_id": "1" })))).join().unwrap());
        assert_eq!(outcome.error_code, Some("invalidRequest"));
    });
}
