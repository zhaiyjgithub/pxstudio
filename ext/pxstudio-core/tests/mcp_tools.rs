//! The 17 PXTOOL-compatible MCP tools: `tools/list` against the fixture
//! copied from PXTOOL's `rpc_dispatcher.cpp`, then each tool on the demo
//! device, one success and the failures (no device, bad arguments, an
//! unknown decoder, a relative path, a file that exists), and the event
//! stream of `wait_capture` over a real socket.
//!
//! The core is one per process, so one test drives it.
use std::{
    io::{Read, Write},
    net::TcpStream,
    path::PathBuf,
    time::{Duration, Instant},
};
use futures_executor::block_on;
use pxstudio_core::{
    api,
    mcp::{self, audit, tools},
    model::CollectMode,
};
use serde_json::{Value, json};
const FIXTURE: &str = include_str!("fixtures/pxtool-tools.json");
fn fixture() -> Vec<Value> {
    serde_json::from_str(FIXTURE).expect("the fixture is JSON")
}
#[test]
fn tools_list_has_the_17_pxtool_tools_with_their_schemas() {
    let fixture = fixture();
    assert_eq!(fixture.len(), 17);
    let list = tools::list(tools::registry());
    // PXTOOL's 17 come first; the tools of the later groups follow.
    assert!(list.len() >= 17);
    for (got, want) in list.iter().zip(&fixture) {
        assert_eq!(got["name"], want["name"]);
        assert_eq!(got["inputSchema"], want["inputSchema"], "the schema of {}", want["name"]);
        assert!(got["description"].as_str().is_some_and(|d| d.len() > 20), "{}", want["name"]);
    }
    // Over JSON-RPC too.
    let reply = mcp::rpc::handle_body(br#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#);
    let mcp::rpc::Reply::Json(200, v) = reply else { panic!("{reply:?}") };
    let names: Vec<&str> = v["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    let names = &names[..17];
    let want: Vec<&str> = fixture.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names[..17], want[..]);
}
// ---- calls ----
fn run(name: &str, args: Value) -> tools::Outcome {
    tools::call(tools::registry(), name, Some(&args))
}
/// The `structuredContent` of a successful call.
fn ok(name: &str, args: Value) -> Value {
    let o = run(name, args.clone());
    assert_eq!(o.error_code, None, "{name} {args}: {}", o.result);
    o.result["structuredContent"].clone()
}
/// The text of a successful call, as JSON.
fn text(name: &str, args: Value) -> Value {
    let o = run(name, args.clone());
    assert_eq!(o.error_code, None, "{name} {args}: {}", o.result);
    serde_json::from_str(o.result["content"][0]["text"].as_str().unwrap()).unwrap()
}
/// The error code of a failed call and its message.
fn err(name: &str, args: Value) -> (String, String) {
    let o = run(name, args.clone());
    let code = o.error_code.unwrap_or_else(|| panic!("{name} {args} succeeded: {}", o.result));
    assert_eq!(o.result["isError"], true);
    (code.to_string(), o.result["structuredContent"]["message"].as_str().unwrap().to_string())
}
fn code(name: &str, args: Value) -> String {
    err(name, args).0
}
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pxstudio-core-mcp-tools-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}
fn path(p: &PathBuf) -> &str {
    p.to_str().unwrap()
}
/// Reads an HTTP response until `done` says it has what it needs or `limit` passes.
fn read_until(stream: &mut TcpStream, limit: Duration, done: impl Fn(&str) -> bool) -> String {
    stream.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
    let started = Instant::now();
    let mut seen = String::new();
    let mut buf = [0u8; 4096];
    while !done(&seen) && started.elapsed() < limit {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => seen.push_str(&String::from_utf8_lossy(&buf[..n])),
            Err(_) => {}
        }
    }
    seen
}
fn sse_request(port: u16, body: &Value) -> TcpStream {
    let body = body.to_string();
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let head = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(body.as_bytes()).unwrap();
    stream
}
fn wait_for(limit: Duration, what: &str, mut cond: impl FnMut() -> bool) {
    let started = Instant::now();
    while !cond() {
        assert!(started.elapsed() < limit, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}
#[test]
fn the_tools_on_the_demo_device() {
    // ---- no device open: what needs one says so ----
    if block_on(api::current_device()).unwrap().is_none() {
        for tool in ["get_channels", "get_capture_status", "stop_capture", "wait_capture", "export_raw_data_csv"] {
            let args = if tool == "export_raw_data_csv" { json!({ "directory": path(&scratch("none")) }) } else { json!({}) };
            assert_eq!(code(tool, args), "missingDevice", "{tool}");
        }
        assert_eq!(code("start_capture", json!({})), "missingDevice");
        assert_eq!(code("add_analyzer", json!({ "analyzerName": "uart" })), "missingDevice");
        assert_eq!(code("start_capture", json!({ "deviceId": "no-such-device" })), "missingDevice");
    }
    // ---- get_devices ----
    let devices = text("get_devices", json!({}));
    let list = devices.as_array().expect("an array, as PXTOOL sends it");
    let demo = list.iter().find(|d| d["display_name"] == "Demo Device").expect("the demo device is listed");
    let demo_id = demo["id"].as_str().unwrap().to_string();
    assert!(list.iter().all(|d| d["id"].is_string() && d["is_active"].is_boolean()));
    assert_eq!(ok("get_devices", json!({}))["count"], list.len());
    // ---- overwrite never deletes a file the writer then fails to replace ----
    if !block_on(api::capture_status()).unwrap().have_data {
        let keep = scratch("keep.dsl");
        std::fs::write(&keep, "old").unwrap();
        assert_eq!(code("save_capture", json!({ "filepath": path(&keep), "overwrite": true })), "noData");
        assert_eq!(std::fs::read_to_string(&keep).unwrap(), "old");
        let keep_dir = scratch("keep-dir");
        std::fs::create_dir_all(&keep_dir).unwrap();
        std::fs::write(keep_dir.join("channel_0.csv"), "old").unwrap();
        assert_eq!(code("export_raw_data_csv", json!({ "directory": path(&keep_dir), "digitalChannels": [0], "overwrite": true })), "noData");
        assert_eq!(std::fs::read_to_string(keep_dir.join("channel_0.csv")).unwrap(), "old");
        assert_eq!(std::fs::read_dir(&keep_dir).unwrap().count(), 1);
    }
    // ---- start_capture opens the device and captures ----
    block_on(api::set_demo_pattern("protocol".into())).expect("pattern");
    assert_eq!(code("start_capture", json!({ "deviceId": "no-such-device" })), "missingDevice");
    assert_eq!(code("start_capture", json!({ "deviceId": 5 })), "invalidRequest", "the schema says string");
    assert_eq!(code("start_capture", json!({ "logicDeviceConfiguration": { "digitalChannels": [0, 99] } })), "channelNotFound");
    assert_eq!(code("start_capture", json!({ "logicDeviceConfiguration": { "glitchFilters": [{ "channelIndex": 0, "threshold": 2 }] } })), "configNotSupported");
    assert_eq!(code("start_capture", json!({ "captureConfiguration": { "captureRatio": 500 } })), "invalidRequest");
    let started = ok(
        "start_capture",
        json!({
            "deviceId": demo_id,
            "logicDeviceConfiguration": { "digitalChannels": [0, 1, 2, 3, 4, 5, 6, 7] },
            "captureConfiguration": { "manualCaptureMode": { "sampleCount": 100000 } },
        }),
    );
    assert_eq!(started["started"], true);
    assert!(started["capture_id"].as_f64().unwrap() >= 1.0, "{started}");
    let waited = ok("wait_capture", json!({ "timeoutSeconds": 120 }));
    assert_eq!(waited["state_name"], "stopped", "{waited}");
    assert_eq!(waited["have_data"], true);
    assert!(waited["samples"].as_f64().unwrap() >= 100000.0, "{waited}");
    // Waiting again for a capture that is over returns at once.
    assert_eq!(ok("wait_capture", json!({}))["state"], 4);
    assert_eq!(code("wait_capture", json!({ "timeoutSeconds": "soon" })), "invalidRequest");
    let status = ok("get_capture_status", json!({}));
    assert_eq!((status["state"].clone(), status["have_view_data"].clone(), status["collect_mode"].clone()), (json!(4), json!(true), json!(0)));
    assert_eq!(status["sample_limit"], 100000.0);
    let channels = text("get_channels", json!({}));
    let channels = channels.as_array().unwrap();
    assert!(channels.len() >= 8, "{channels:?}");
    let enabled: Vec<i64> = channels.iter().filter(|c| c["enabled"] == true).map(|c| c["index"].as_i64().unwrap()).collect();
    assert_eq!(enabled, [0, 1, 2, 3, 4, 5, 6, 7]);
    assert!(channels.iter().all(|c| c["type"] == 0 && c["name"].is_string()));
    // stop_capture with nothing running is the core's answer, not a crash.
    let stopped = run("stop_capture", json!({}));
    println!("stop_capture while idle: {}", stopped.result["content"][0]["text"]);
    // ---- analyzers ----
    let available = text("list_analyzers", json!({}));
    let uart = available.as_array().unwrap().iter().find(|d| d["id"] == "uart_c").expect("uart_c is listed");
    assert_eq!(uart["channel_info"].as_array().unwrap().len() as i64, uart["channels"].as_i64().unwrap() + uart["optional_channels"].as_i64().unwrap(), "{uart}");
    assert!(!uart["channel_info"].as_array().unwrap().is_empty());
    let options = ok("get_analyzer_options", json!({ "analyzerName": "uart" }));
    assert_eq!(options["id"], "uart_c");
    assert!(options["options"].as_array().unwrap().iter().any(|o| o["id"] == "baudrate"), "{options}");
    assert!(options["channels"].as_array().unwrap().iter().any(|c| c["idn"] == "rx"), "{options}");
    assert_eq!(code("get_analyzer_options", json!({ "analyzerName": "nope" })), "decoderNotFound");
    assert_eq!(code("get_analyzer_options", json!({})), "invalidRequest");
    assert_eq!(code("add_analyzer", json!({ "analyzerName": "nope" })), "decoderNotFound");
    assert_eq!(code("add_analyzer", json!({ "analyzerName": "uart", "settings": { "channelMap": { "rx": "five" } } })), "invalidRequest");
    let added = ok(
        "add_analyzer",
        json!({ "analyzerName": "uart", "analyzerLabel": "Console", "settings": { "options": { "baudrate": 115200 }, "channelMap": { "rx": 5 } } }),
    );
    let id = added["analyzerId"].as_str().expect("an analyzer id").to_string();
    assert_eq!((added["decoder_id"].clone(), added["missing_channels"].clone()), (json!("uart_c"), json!(false)), "{added}");
    let loaded = text("list_analyzers", json!({ "loaded": true }));
    assert!(loaded.as_array().unwrap().iter().any(|d| d["analyzerId"] == id.as_str()), "{loaded}");
    let results = ok("get_analyzer_results", json!({ "analyzerId": id, "maxCount": 5 }));
    assert!(results["total"].as_f64().unwrap() > 5.0, "{results}");
    assert_eq!((results["returned"].clone(), results["truncated"].clone(), results["next_offset"].clone()), (json!(5.0), json!(true), json!(5.0)));
    let first = text("get_analyzer_results", json!({ "analyzerId": id, "maxCount": 5 }));
    let first = first.as_array().unwrap();
    assert_eq!(first.len(), 5);
    for a in first {
        assert!(a["start_sample"].is_number() && a["end_sample"].is_number() && a["texts"].is_array() && a["ann_class"].is_number());
    }
    // The next page starts where the first ended, in time order.
    let second = text("get_analyzer_results", json!({ "analyzerId": id, "maxCount": 5, "offset": 5 }));
    let second = second.as_array().unwrap();
    assert!(second[0]["start_sample"].as_f64() >= first[4]["start_sample"].as_f64());
    let all = text("get_analyzer_results", json!({ "analyzerId": id, "maxCount": 10000 }));
    assert_eq!(all.as_array().unwrap().len() as f64, results["total"].as_f64().unwrap());
    assert_eq!(&all.as_array().unwrap()[..5], first.as_slice());
    // A sample range.
    let end = first[4]["end_sample"].as_f64().unwrap();
    let ranged = text("get_analyzer_results", json!({ "analyzerId": id, "startSample": 0, "endSample": end }));
    assert!(ranged.as_array().unwrap().len() >= 5 && (ranged.as_array().unwrap().len() as f64) < results["total"].as_f64().unwrap());
    assert_eq!(code("get_analyzer_results", json!({ "analyzerId": "no-such" })), "decoderNotFound");
    assert_eq!(code("get_analyzer_results", json!({ "analyzerId": id, "maxCount": 0 })), "invalidRequest");
    assert_eq!(code("get_analyzer_results", json!({})), "invalidRequest");
    assert_eq!(code("remove_analyzer", json!({ "analyzerId": "no-such" })), "decoderNotFound");
    // A decoder stacked on another.
    let stacked = err("add_analyzer", json!({ "analyzerName": "uart", "stackOnAnalyzerId": "no-such" }));
    println!("stack on a missing parent: {stacked:?}");
    // ---- exports: the path rules ----
    let csv_dir = scratch("raw-csv");
    let _ = std::fs::remove_dir_all(&csv_dir);
    for bad in ["relative/dir", "raw-csv"] {
        let (c, m) = err("export_raw_data_csv", json!({ "directory": bad }));
        assert_eq!(c, "invalidRequest", "{bad}");
        assert!(m.contains("absolute"), "{m}");
    }
    let (c, m) = err("export_raw_data_csv", json!({ "directory": path(&scratch("no-parent").join("deeper").join("out")) }));
    assert_eq!((c.as_str(), m.contains("parent")), ("invalidRequest", true), "{m}");
    assert_eq!(code("export_raw_data_csv", json!({ "directory": path(&csv_dir), "digitalChannels": [40] })), "channelNotFound");
    assert!(!csv_dir.exists(), "a refused export made nothing");
    let done = ok("export_raw_data_csv", json!({ "directory": path(&csv_dir), "digitalChannels": [0, 5] }));
    assert_eq!(done["files"].as_array().unwrap().len(), 2, "{done}");
    for n in [0, 5] {
        let text = std::fs::read_to_string(csv_dir.join(format!("channel_{n}.csv"))).expect("a file per channel");
        assert!(text.lines().count() > 10, "{text:.200}");
    }
    let (c, m) = err("export_raw_data_csv", json!({ "directory": path(&csv_dir), "digitalChannels": [0] }));
    assert_eq!((c.as_str(), m.contains("file exists")), ("invalidRequest", true), "{m}");
    ok("export_raw_data_csv", json!({ "directory": path(&csv_dir), "digitalChannels": [0], "overwrite": true }));
    let everything = ok("export_raw_data_csv", json!({ "directory": path(&csv_dir) }));
    assert!(csv_dir.join("raw_data.csv").is_file(), "{everything}");
    let bin_dir = scratch("raw-bin");
    let _ = std::fs::remove_dir_all(&bin_dir);
    ok("export_raw_data_binary", json!({ "directory": path(&bin_dir), "digitalChannels": [1, 2] }));
    assert!(std::fs::metadata(bin_dir.join("raw_data.bin")).unwrap().len() > 0);
    assert_eq!(code("export_raw_data_binary", json!({ "directory": path(&bin_dir), "digitalChannels": [1] })), "invalidRequest");
    assert_eq!(code("export_raw_data_binary", json!({})), "invalidRequest");
    let table = scratch("table.csv");
    let _ = std::fs::remove_file(&table);
    assert_eq!(code("export_data_table_csv", json!({ "filepath": "table.csv" })), "invalidRequest");
    assert_eq!(
        code("export_data_table_csv", json!({ "filepath": path(&table), "analyzers": [{ "analyzerId": "no-such" }] })),
        "decoderNotFound"
    );
    assert_eq!(code("export_data_table_csv", json!({ "filepath": path(&table), "analyzers": [{ "analyzerId": id, "radixType": 9 }] })), "invalidRequest");
    assert!(!table.exists());
    ok("export_data_table_csv", json!({ "filepath": path(&table), "analyzers": [{ "analyzerId": id, "radixType": 3 }] }));
    let rows = std::fs::read_to_string(&table).unwrap();
    assert!(rows.lines().count() > 5 && rows.starts_with("Id,Time[ns]"), "{rows:.200}");
    assert_eq!(code("export_data_table_csv", json!({ "filepath": path(&table), "analyzers": [{ "analyzerId": id }] })), "invalidRequest");
    // The demo session already has several analyzers: one has to be named.
    assert!(block_on(api::decoders()).unwrap().len() > 1);
    let (c, m) = err("export_data_table_csv", json!({ "filepath": path(&table), "overwrite": true }));
    assert_eq!((c.as_str(), m.contains("name the analyzer")), ("invalidRequest", true), "{m}");
    ok("export_data_table_csv", json!({ "filepath": path(&table), "overwrite": true, "analyzers": [{ "analyzerId": id }] }));
    // ---- save, load, close ----
    let saved = scratch("capture.dsl");
    let _ = std::fs::remove_file(&saved);
    assert_eq!(code("save_capture", json!({ "filepath": "capture.dsl" })), "invalidRequest");
    ok("save_capture", json!({ "filepath": path(&saved) }));
    assert!(std::fs::metadata(&saved).unwrap().len() > 0);
    assert!(std::fs::read_dir(saved.parent().unwrap()).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().starts_with(".pxstudio-tmp")));
    assert_eq!(code("save_capture", json!({ "filepath": path(&saved) })), "invalidRequest");
    ok("save_capture", json!({ "filepath": path(&saved), "overwrite": true }));
    assert_eq!(code("load_capture", json!({ "filepath": "capture.dsl" })), "invalidRequest");
    assert_eq!(code("load_capture", json!({ "filepath": path(&scratch("missing.dsl")) })), "invalidRequest");
    assert_eq!(code("load_capture", json!({})), "invalidRequest");
    let before = block_on(api::sessions()).unwrap();
    let loaded = ok("load_capture", json!({ "filepath": path(&saved) }));
    assert_eq!(loaded["status"], "loaded");
    let new_id = loaded["session_id"].as_i64().unwrap() as i32;
    let after = block_on(api::sessions()).unwrap();
    assert_eq!(after.len(), before.len() + 1);
    assert!(after.iter().any(|s| s.id == new_id && s.active && s.have_data), "the loaded file is the active session");
    assert!(loaded["decoders"].as_array().unwrap().iter().any(|d| d["decoder_id"] == "uart_c"), "{loaded}");
    // A call for another session switches to it, as a click on its tab does.
    let other = before.iter().find(|s| s.active).unwrap().id;
    let in_other = ok("get_capture_status", json!({ "session_id": other }));
    assert_eq!(in_other["state"], 4);
    assert!(block_on(api::sessions()).unwrap().iter().any(|s| s.id == other && s.active));
    assert_eq!(code("get_capture_status", json!({ "session_id": 99999 })), "invalidRequest");
    // close_capture closes the active session; the last one stays.
    let closed = ok("close_capture", json!({ "session_id": new_id }));
    assert_eq!((closed["closed"].clone(), closed["session_id"].clone()), (json!(true), json!(new_id)));
    assert_eq!(block_on(api::sessions()).unwrap().len(), before.len());
    let ids: Vec<i32> = block_on(api::sessions()).unwrap().iter().map(|s| s.id).collect();
    for extra in ids.iter().skip(1) {
        block_on(api::close_session(*extra)).unwrap();
    }
    let last = ok("close_capture", json!({}));
    assert_eq!(last["closed"], false, "{last}");
    assert_eq!(block_on(api::sessions()).unwrap().len(), 1);
    // ---- remove_analyzer ----
    let active_decoders = block_on(api::decoders()).unwrap();
    if let Some(d) = active_decoders.first() {
        assert_eq!(ok("remove_analyzer", json!({ "analyzerId": d.instance_id }))["removed"], d.instance_id.as_str());
        assert!(!block_on(api::decoders()).unwrap().iter().any(|x| x.instance_id == d.instance_id));
    }
    // ---- wait_capture as an event stream over a real socket ----
    let server = mcp::Server::bind(0).expect("bind");
    let port: u16 = server.address().rsplit(':').next().unwrap().parse().unwrap();
    // A capture that does not end by itself (loop mode), so the stream has time to send progress.
    block_on(api::set_collect_mode(CollectMode::Loop)).unwrap();
    ok("start_capture", json!({}));
    let request = json!({ "jsonrpc": "2.0", "id": 41, "method": "tools/call", "params": { "name": "wait_capture", "arguments": { "timeoutSeconds": 60 }, "_meta": { "progressToken": "tok" } } });
    let mut stream = sse_request(port, &request);
    let seen = read_until(&mut stream, Duration::from_secs(8), |s| s.matches("notifications/progress").count() >= 2 || s.contains("\"id\":41"));
    println!("stream:\n{seen}");
    assert!(seen.starts_with("HTTP/1.1 200"), "{seen}");
    assert!(seen.to_ascii_lowercase().contains("content-type: text/event-stream"), "{seen}");
    let progress = seen.matches("notifications/progress").count();
    if progress >= 2 {
        assert!(seen.contains("\"progressToken\":\"tok\""), "{seen}");
        // The client leaves: the wait ends, recorded as a failed wait_capture.
        let waits = || audit::recent().iter().filter(|c| c.tool == "wait_capture").count();
        let before = waits();
        drop(stream);
        wait_for(Duration::from_secs(5), "the wait ends when the client leaves", || waits() > before);
        let last = audit::recent().into_iter().find(|c| c.tool == "wait_capture").unwrap();
        assert!((last.ok, last.error_code.as_str()) == (false, "cancelled"), "{last:?}");
        ok("stop_capture", json!({}));
    } else {
        // The loop capture ended on its own: the result came as an event.
        assert!(seen.contains("\"id\":41"), "{seen}");
    }
    block_on(api::set_collect_mode(CollectMode::Single)).unwrap();
    wait_for(Duration::from_secs(30), "the capture stops", || !block_on(api::capture_status()).unwrap().state.is_running());
    // A capture that ends while the stream is open: the result arrives as the last event.
    ok("start_capture", json!({ "captureConfiguration": { "manualCaptureMode": { "sampleCount": 100000 } } }));
    let mut stream = sse_request(port, &json!({ "jsonrpc": "2.0", "id": 42, "method": "tools/call", "params": { "name": "wait_capture" } }));
    let seen = read_until(&mut stream, Duration::from_secs(20), |s| s.contains("\"id\":42"));
    assert!(seen.contains("\"id\":42") && seen.contains("\"isError\":false"), "{seen}");
    drop(stream);
    // Without `text/event-stream` in Accept the answer is plain JSON.
    let body = json!({ "jsonrpc": "2.0", "id": 43, "method": "tools/call", "params": { "name": "wait_capture" } }).to_string();
    let mut plain = TcpStream::connect(("127.0.0.1", port)).unwrap();
    plain
        .write_all(format!("POST / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes())
        .unwrap();
    let seen = read_until(&mut plain, Duration::from_secs(20), |s| s.contains("\"id\":43"));
    assert!(seen.contains("application/json") && !seen.contains("text/event-stream"), "{seen}");
    server.shutdown();
}
