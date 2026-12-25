//! Open point of the MCP design (§11), settled here for `tiny_http` 0.12:
//! how a streamed response (SSE, for `wait_capture` in phase 3) behaves, and
//! whether the thread writing it ends when the client disconnects.
//!
//! Findings, each pinned by a test below:
//! 1. A plain `Response` over a `Read` does not deliver small events: its
//!    chunk encoder holds 8 KB before it writes and the connection's
//!    `BufWriter` 1 KB, and `io::copy` never flushes. An event of a few
//!    bytes every second reaches the client after minutes, and a
//!    disconnect is noticed only by the write that finally fails.
//! 2. `Request::upgrade(protocol, response)` writes the headers (status as
//!    given, so 200 works, plus `Connection: upgrade` and `Upgrade: <protocol>`)
//!    and returns the raw stream. Written and flushed per event, events
//!    arrive at once, and the first write after the client left fails
//!    (EPIPE / reset), so the thread ends within one event interval.
//!    Phase 3 should stream through that, one flush per event.
use std::{
    io::{Read, Write},
    net::TcpStream,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use tiny_http::{Header, Response, StatusCode};

fn client(port: u16) -> TcpStream {
    let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
    client
        .write_all(format!("POST / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept: text/event-stream\r\nContent-Length: 0\r\n\r\n").as_bytes())
        .unwrap();
    client
}

/// Reads until `count` events (`data: `) have arrived or `limit` passed;
/// returns what came and how many events.
fn read_events(client: &mut TcpStream, count: usize, limit: Duration) -> (String, usize) {
    client.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
    let started = Instant::now();
    let mut seen = String::new();
    let mut buf = [0u8; 1024];
    while seen.matches("data: ").count() < count && started.elapsed() < limit {
        match client.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => seen.push_str(&String::from_utf8_lossy(&buf[..n])),
            Err(_) => {}
        }
    }
    let n = seen.matches("data: ").count();
    (seen, n)
}

fn sse_headers() -> Vec<Header> {
    vec![
        Header::from_bytes("Content-Type", "text/event-stream").unwrap(),
        Header::from_bytes("Cache-Control", "no-cache").unwrap(),
    ]
}

/// A source that yields one small event every 50 ms and counts the polls.
struct Events {
    polls: Arc<AtomicUsize>,
}

impl Read for Events {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        std::thread::sleep(Duration::from_millis(50));
        let n = self.polls.fetch_add(1, Ordering::SeqCst);
        let event = format!("data: {n}\n\n");
        buf[..event.len()].copy_from_slice(event.as_bytes());
        Ok(event.len())
    }
}

#[test]
fn a_plain_response_holds_small_events_back() {
    let http = Arc::new(tiny_http::Server::http("127.0.0.1:0").unwrap());
    let port = http.server_addr().to_ip().unwrap().port();
    let polls = Arc::new(AtomicUsize::new(0));
    let (p, h) = (polls.clone(), http.clone());
    // The writer thread is left to end on its own (it ends at the first
    // failed write, after the test's process has gone).
    std::thread::spawn(move || {
        let request = h.recv().unwrap();
        let _ = request.respond(Response::new(StatusCode(200), sse_headers(), Events { polls: p }, None, None));
    });
    let mut c = client(port);
    let (seen, events) = read_events(&mut c, 1, Duration::from_millis(1500));
    println!("plain Response: {events} events in 1.5 s ({} polls, {} bytes received)", polls.load(Ordering::SeqCst), seen.len());
    assert!(polls.load(Ordering::SeqCst) >= 20, "the source was not polled");
    assert_eq!(events, 0, "small events were delivered: {seen:?}");
}

#[test]
fn an_upgraded_stream_delivers_each_event_and_ends_when_the_client_leaves() {
    let http = Arc::new(tiny_http::Server::http("127.0.0.1:0").unwrap());
    let port = http.server_addr().to_ip().unwrap().port();
    let writes = Arc::new(AtomicUsize::new(0));
    let ended = Arc::new(AtomicBool::new(false));
    let (w, e, h) = (writes.clone(), ended.clone(), http.clone());
    let worker = std::thread::spawn(move || {
        let request = h.recv().unwrap();
        let head = Response::new(StatusCode(200), sse_headers(), std::io::empty(), Some(0), None);
        let mut stream = request.upgrade("sse", head);
        // One event per 100 ms, flushed; the first failed write ends it.
        loop {
            let n = w.fetch_add(1, Ordering::SeqCst);
            if stream.write_all(format!("data: {n}\n\n").as_bytes()).is_err() || stream.flush().is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        e.store(true, Ordering::SeqCst);
    });
    let mut c = client(port);
    let started = Instant::now();
    let (seen, events) = read_events(&mut c, 3, Duration::from_secs(3));
    let three = started.elapsed();
    assert!(events >= 3, "{seen:?}");
    assert!(three < Duration::from_secs(1), "events were delayed: {three:?}");
    assert!(seen.starts_with("HTTP/1.1 200"), "{seen}");
    assert!(seen.to_ascii_lowercase().contains("content-type: text/event-stream"), "{seen}");
    drop(c);
    let left = Instant::now();
    while !ended.load(Ordering::SeqCst) && left.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(10));
    }
    println!(
        "upgraded stream: 3 events in {three:?}; the writer ended {:?} after the disconnect, {} writes",
        left.elapsed(),
        writes.load(Ordering::SeqCst)
    );
    assert!(ended.load(Ordering::SeqCst), "the writer did not end within 5 s");
    assert!(left.elapsed() < Duration::from_secs(1), "{:?}", left.elapsed());
    worker.join().unwrap();
}
