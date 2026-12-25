//! The PXStudio MCP tools of phase 4 (devices and channels, trigger and
//! glitch filter, sessions and files, measurements, cursors and the view,
//! decoders, search, math and display) on the demo device: for each one a
//! success, a failure, and, where it writes, the matching read tool giving
//! the new value back. The core is one per process, so one test drives it.
use std::path::PathBuf;
use futures_executor::block_on;
use pxstudio_core::{
    api,
    mcp::tools::{self, Outcome},
};
use serde_json::{Value, json};
const TIMEOUT: u64 = 120_000;
fn run(name: &str, args: Value) -> Outcome {
    tools::call(tools::registry(), name, Some(&args))
}
/// The `structuredContent` of a successful call.
fn ok(name: &str, args: Value) -> Value {
    let o = run(name, args.clone());
    assert_eq!(o.error_code, None, "{name} {args}: {}", o.result);
    o.result["structuredContent"].clone()
}
/// The error code and message of a failed call.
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
    let dir = std::env::temp_dir().join(format!("pxstudio-core-mcp-studio-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}
fn path(p: &PathBuf) -> &str {
    p.to_str().unwrap()
}
fn capture(instant: bool) {
    block_on(async {
        api::start_capture(instant).await.expect("start");
        api::wait_for_capture(TIMEOUT).await.expect("the capture ends");
    });
}
#[test]
fn registry_is_well_formed() {
    let list = tools::list(tools::registry());
    let mut names: Vec<&str> = list.iter().map(|t| t["name"].as_str().unwrap()).collect();
    let total = names.len();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), total, "tool names are unique");
    for t in &list {
        let (name, description) = (t["name"].as_str().unwrap(), t["description"].as_str().unwrap());
        assert!(description.len() > 30, "{name} has a description");
        assert_eq!(t["inputSchema"]["type"], "object", "{name}");
        // A tool that runs in a session says what the session id does.
        if t["inputSchema"]["properties"].get("session_id").is_some() && !description.contains("session_id") {
            panic!("{name} takes session_id but does not say it switches sessions");
        }
    }
    let have = |n: &str| names.contains(&n);
    for n in [
        "list_device_options", "set_device_option", "open_device", "get_channel_config", "set_channel_config", "get_sample_config",
        "set_sample_config", "set_collect_mode", "set_demo_pattern", "get_trigger", "set_logic_trigger", "set_dso_trigger",
        "get_glitch_filter", "apply_glitch_filter", "clear_glitch_filter", "list_sessions", "create_session", "activate_session",
        "load_config", "store_config", "default_config", "list_export_formats", "export_data", "get_measurements",
        "get_dso_measurements", "dso_auto_set", "add_cursor", "move_cursor", "remove_cursor", "clear_cursors", "add_y_cursor",
        "move_y_cursor", "remove_y_cursor", "clear_y_cursors", "set_measure_point", "clear_measure_point", "get_view", "zoom",
        "zoom_fit", "show_region", "set_scale_offset", "update_analyzer", "add_stacked_analyzer", "update_stacked_analyzer",
        "remove_stacked_analyzer", "set_decode_range", "set_annotation_format", "get_analyzer_state", "wait_analyzers",
        "search_annotations", "export_protocol", "search_pattern", "get_functions", "set_math", "set_fft", "set_xy",
        "get_display_options", "set_display_options",
    ] {
        assert!(have(n), "{n} is registered");
    }
}
#[test]
fn the_studio_tools_on_the_demo_device() {
    // ---- no device: what needs one says so ----
    if block_on(api::current_device()).unwrap().is_none() {
        for (tool, args) in [
            ("list_device_options", json!({})),
            ("get_sample_config", json!({})),
            ("get_trigger", json!({})),
            ("get_view", json!({})),
            ("add_cursor", json!({ "sample": 1 })),
            ("get_functions", json!({})),
            ("get_analyzer_state", json!({})),
        ] {
            assert_eq!(code(tool, args), "missingDevice", "{tool}");
        }
    }
    // ---- open_device ----
    assert_eq!(code("open_device", json!({ "device_id": "no-such-device" })), "missingDevice");
    assert_eq!(code("open_device", json!({})), "invalidRequest");
    assert_eq!(code("open_device", json!({ "device_id": 5 })), "invalidRequest");
    let devices = block_on(api::devices()).unwrap();
    let demo = devices.iter().find(|d| d.name == "Demo Device").expect("the demo device");
    let opened = ok("open_device", json!({ "device_id": demo.id }));
    assert_eq!((opened["device"]["is_demo"].clone(), opened["device"]["work_mode"].clone()), (json!(true), json!("logic")), "{opened}");
    block_on(api::set_view_width(1000)).unwrap();
    // ---- set_demo_pattern, set_sample_config, set_collect_mode ----
    let (c, m) = err("set_demo_pattern", json!({ "pattern": "no-such" }));
    assert_eq!((c.as_str(), m.contains("protocol")), ("invalidRequest", true), "{m}");
    assert_eq!(code("set_demo_pattern", json!({})), "invalidRequest");
    assert_eq!(ok("set_demo_pattern", json!({ "pattern": "protocol" }))["demo_pattern"], "protocol");
    assert_eq!(ok("get_sample_config", json!({}))["demo_pattern"], "protocol");
    assert_eq!(code("set_sample_config", json!({})), "invalidRequest", "nothing to set");
    assert_eq!(code("set_sample_config", json!({ "work_mode": "plasma" })), "invalidRequest");
    assert_eq!(code("set_sample_config", json!({ "sample_rate_hz": 0 })), "invalidRequest");
    let config = ok("get_sample_config", json!({}));
    let rate = config["sample_rates_hz"].as_array().unwrap().iter().filter_map(Value::as_u64).min().expect("a sample rate");
    let set = ok("set_sample_config", json!({ "sample_rate_hz": rate, "sample_limit": 100000 }));
    assert_eq!((set["sample_rate_hz"].clone(), set["sample_limit"].clone()), (json!(rate), json!(100000)), "{set}");
    assert_eq!(ok("get_sample_config", json!({}))["sample_limit"], 100000);
    assert_eq!(code("set_collect_mode", json!({ "mode": "forever" })), "invalidRequest");
    assert_eq!(code("set_collect_mode", json!({})), "invalidRequest");
    let repeat = ok("set_collect_mode", json!({ "mode": "repeat", "repeat_interval_s": 2.0 }));
    assert_eq!((repeat["collect_mode"].clone(), repeat["repeat_interval_s"].clone()), (json!("repeat"), json!(2.0)), "{repeat}");
    assert_eq!(ok("get_sample_config", json!({}))["collect_mode"], "repeat");
    assert_eq!(ok("set_collect_mode", json!({ "mode": "single" }))["collect_mode"], "single");
    // ---- device options ----
    let options = ok("list_device_options", json!({}));
    let list = options["options"].as_array().unwrap();
    assert_eq!(options["count"], list.len());
    assert!(!list.is_empty(), "the demo has options");
    assert_eq!(code("set_device_option", json!({ "id": "no-such-option", "value": true })), "configNotSupported");
    assert_eq!(code("set_device_option", json!({ "id": "x" })), "invalidRequest");
    assert_eq!(code("set_device_option", json!({ "id": "x", "value": [1] })), "invalidRequest");
    let mut changed = 0;
    for o in list.iter().filter(|o| o["locked"] == false) {
        let id = o["id"].as_str().unwrap();
        let (new, wrong) = match o["kind"].as_str().unwrap() {
            "bool" => (json!(!o["value"].as_bool().unwrap()), json!("yes")),
            "choice" => match o["choices"].as_array().unwrap().iter().find(|c| Some(c["id"].as_str().unwrap()) != o["value"].as_str()) {
                Some(c) => (c["id"].clone(), json!(true)),
                None => continue,
            },
            _ => continue,
        };
        assert_eq!(code("set_device_option", json!({ "id": id, "value": wrong })), "invalidRequest", "{id}: the wrong type");
        let set = ok("set_device_option", json!({ "id": id, "value": new }));
        assert_eq!(set["option"]["value"], new, "{id}: reads back");
        let read = ok("list_device_options", json!({}));
        let again = read["options"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap();
        assert_eq!(again["value"], new, "{id}: list_device_options agrees");
        changed += 1;
        if changed == 2 {
            break;
        }
    }
    assert!(changed > 0, "the demo has a bool or choice option to change: {options}");
    let choice = list.iter().find(|o| o["kind"] == "choice" && o["locked"] == false && o["choices"].as_array().unwrap().len() > 1);
    if let Some(o) = choice {
        let (c, m) = err("set_device_option", json!({ "id": o["id"], "value": "no-such-choice" }));
        assert_eq!((c.as_str(), m.contains("takes one of")), ("configInvalid", true), "{m}");
    }
    // ---- channels ----
    assert_eq!(code("set_channel_config", json!({ "channel": 0 })), "invalidRequest", "nothing to set");
    assert_eq!(code("set_channel_config", json!({ "channel": 99, "name": "x" })), "channelNotFound");
    assert_eq!(code("set_channel_config", json!({ "channel": 0, "coupling": "xx" })), "invalidRequest");
    assert_eq!(code("get_channel_config", json!({ "channel": 99 })), "channelNotFound");
    let set = ok("set_channel_config", json!({ "channel": 0, "name": "CLK", "enabled": true }));
    assert_eq!((set["channel"]["name"].clone(), set["channel"]["enabled"].clone()), (json!("CLK"), json!(true)), "{set}");
    let read = ok("get_channel_config", json!({ "channel": 0 }));
    assert_eq!(read["channels"][0]["name"], "CLK");
    assert_eq!(read["channels"][0]["type"], "logic");
    let off = ok("set_channel_config", json!({ "channel": 3, "enabled": false }));
    assert_eq!(off["channel"]["enabled"], false);
    assert_eq!(ok("get_channel_config", json!({ "channel": 3 }))["channels"][0]["enabled"], false);
    ok("set_channel_config", json!({ "channel": 3, "enabled": true }));
    assert!(ok("get_channel_config", json!({}))["count"].as_u64().unwrap() >= 8);
    // ---- trigger ----
    let trigger = ok("get_trigger", json!({}));
    let width = trigger["capabilities"]["channels"].as_u64().unwrap() as usize;
    assert!(trigger["capabilities"]["logic"] == true && width >= 8, "{trigger}");
    let simple = format!("R1{}", "X".repeat(width - 2));
    let set = ok("set_logic_trigger", json!({ "enabled": true, "position": 30, "simple": simple }));
    assert_eq!((set["logic"]["enabled"].clone(), set["logic"]["position"].clone(), set["logic"]["simple"].clone()), (json!(true), json!(30), json!(simple)), "{set}");
    assert_eq!(ok("get_trigger", json!({}))["logic"]["simple"], json!(simple));
    assert_eq!(code("set_logic_trigger", json!({})), "invalidRequest");
    assert_eq!(code("set_logic_trigger", json!({ "mode": "quantum" })), "invalidRequest");
    assert_eq!(code("set_logic_trigger", json!({ "position": -1 })), "invalidRequest");
    assert_eq!(code("set_logic_trigger", json!({ "mode": "advanced", "stages": [{ "count": 2 }] })), "configNotSupported", "the demo has no advanced trigger");
    assert_eq!(ok("get_trigger", json!({}))["logic"]["mode"], "simple", "a refused trigger changed nothing");
    assert_eq!(code("set_dso_trigger", json!({ "slope": "sideways" })), "invalidRequest");
    assert_eq!(code("set_dso_trigger", json!({ "position": 100 })), "invalidRequest");
    ok("set_logic_trigger", json!({ "enabled": false }));
    assert_eq!(ok("get_trigger", json!({}))["logic"]["enabled"], false);
    // ---- the glitch filter needs data ----
    assert_eq!(ok("get_glitch_filter", json!({}))["block"], "no_data");
    assert_eq!(code("apply_glitch_filter", json!({ "channels": [{ "index": 0, "invert": true }] })), "noData");
    capture(false);
    let glitch = ok("get_glitch_filter", json!({}));
    assert_eq!((glitch["applied"].clone(), glitch["block"].clone()), (json!(false), json!("none")), "{glitch}");
    assert_eq!(code("apply_glitch_filter", json!({ "channels": [] })), "invalidRequest");
    assert_eq!(code("apply_glitch_filter", json!({ "channels": [{ "index": 99, "invert": true }] })), "invalidRequest");
    assert_eq!(code("apply_glitch_filter", json!({ "channels": [{ "index": 0, "threshold": 0 }] })), "invalidRequest");
    assert_eq!(code("apply_glitch_filter", json!({ "channels": [{ "index": 0, "mode": "wide" }] })), "invalidRequest");
    assert_eq!(code("apply_glitch_filter", json!({ "channels": [{ "invert": true }] })), "invalidRequest");
    let applied = ok("apply_glitch_filter", json!({ "channels": [{ "index": 0, "enabled": false, "invert": true }] }));
    assert_eq!(applied["applied"], true, "{applied}");
    let read = ok("get_glitch_filter", json!({}));
    assert_eq!((read["applied"].clone(), read["channels"][0]["invert"].clone()), (json!(true), json!(true)), "{read}");
    let cleared = ok("clear_glitch_filter", json!({}));
    assert_eq!(cleared["applied"], false);
    assert_eq!(ok("get_glitch_filter", json!({}))["channels"][0]["invert"], false);
    // ---- the view and the cursors ----
    let fit = ok("zoom_fit", json!({}));
    assert_eq!(fit["width_px"], 1000, "{fit}");
    assert_eq!(ok("get_view", json!({}))["scale_s_per_px"], fit["scale_s_per_px"]);
    let rate_hz = fit["sample_rate_hz"].as_f64().unwrap();
    assert!(rate_hz > 0.0);
    let added = ok("add_cursor", json!({ "sample": 1000 }));
    let key = added["key"].as_u64().unwrap();
    assert_eq!(added["cursors"][0]["sample"], 1000, "{added}");
    assert!((added["cursors"][0]["time_s"].as_f64().unwrap() - 1000.0 / rate_hz).abs() < 1e-12);
    let moved = ok("move_cursor", json!({ "key": key, "sample": 2500 }));
    assert_eq!(moved["cursors"][0]["sample"], 2500);
    assert_eq!(ok("get_view", json!({}))["cursors"][0]["sample"], 2500, "get_view reads what move_cursor wrote");
    assert_eq!(code("add_cursor", json!({ "sample": -1 })), "invalidRequest");
    assert_eq!(code("move_cursor", json!({ "key": key + 99, "sample": 5 })), "invalidRequest");
    assert_eq!(code("remove_cursor", json!({ "key": key + 99 })), "invalidRequest");
    assert_eq!(code("move_cursor", json!({ "key": key })), "invalidRequest");
    ok("add_cursor", json!({ "sample": 4000 }));
    assert_eq!(ok("get_view", json!({}))["cursors"].as_array().unwrap().len(), 2);
    assert_eq!(ok("remove_cursor", json!({ "key": key }))["cursors"].as_array().unwrap().len(), 1);
    assert_eq!(ok("clear_cursors", json!({}))["cursors"].as_array().unwrap().len(), 0);
    assert_eq!(code("add_y_cursor", json!({ "channel": 0, "volts": 0.5 })), "invalidRequest", "logic channels take none");
    assert_eq!(code("add_y_cursor", json!({ "channel": 0 })), "invalidRequest");
    assert_eq!(code("zoom", json!({ "steps": "a lot" })), "invalidRequest");
    let zoomed = ok("zoom", json!({ "steps": 2 }));
    assert!(zoomed["scale_s_per_px"].as_f64().unwrap() < fit["scale_s_per_px"].as_f64().unwrap(), "zooming in shrinks the scale: {zoomed}");
    assert_eq!(ok("get_view", json!({}))["scale_s_per_px"], zoomed["scale_s_per_px"]);
    let region = ok("show_region", json!({ "start_sample": 20000, "end_sample": 30000 }));
    let first = region["offset_samples"].as_f64().unwrap();
    let last = first + region["width_px"].as_f64().unwrap() * region["samples_per_pixel"].as_f64().unwrap();
    assert!(first <= 20000.0 && last >= 30000.0, "the region is in view: {region}");
    assert!(last - first < 200000.0, "and the view is zoomed to it: {region}");
    assert_eq!(ok("get_view", json!({}))["offset_samples"], region["offset_samples"]);
    assert_eq!(code("show_region", json!({ "start_sample": 9, "end_sample": 3 })), "invalidRequest");
    assert_eq!(code("show_region", json!({ "start_sample": 5 })), "invalidRequest");
    let scale = fit["scale_s_per_px"].as_f64().unwrap() / 4.0;
    let scaled = ok("set_scale_offset", json!({ "scale": scale, "offset": 0 }));
    assert!((scaled["scale_s_per_px"].as_f64().unwrap() - scale).abs() < scale * 1e-6, "{scaled}");
    assert_eq!(code("set_scale_offset", json!({ "scale": scale })), "invalidRequest");
    assert_eq!(code("set_scale_offset", json!({ "scale": -1.0, "offset": 0 })), "invalidRequest");
    ok("zoom_fit", json!({}));
    // ---- measurements ----
    assert_eq!(code("set_measure_point", json!({ "channel": 0 })), "invalidRequest");
    let found = block_on(api::search_all("XXR".to_string(), 10)).unwrap().hits;
    let at = found.first().copied().unwrap_or(5000.0) as u64;
    let point = ok("set_measure_point", json!({ "channel": 2, "sample": at }));
    assert_eq!((point["measure_point"]["channel"].clone(), point["measure_point"]["sample"].clone()), (json!(2), json!(at)), "{point}");
    let m = ok("get_measurements", json!({}));
    assert_eq!(m["measure_point"]["sample"], json!(at));
    assert_eq!(m["count"].as_u64().unwrap(), m["measurements"].as_array().unwrap().len() as u64);
    assert!(m["measurements"].as_array().unwrap().iter().any(|x| x["kind"] == "frequency" || x["kind"] == "period" || x["kind"] == "width"), "{m}");
    assert!(ok("clear_measure_point", json!({}))["measure_point"].is_null());
    assert!(ok("get_measurements", json!({}))["measure_point"].is_null());
    assert_eq!(ok("get_dso_measurements", json!({}))["count"], 0, "none outside the dso mode");
    let (c, _) = err("dso_auto_set", json!({ "channel": 0 }));
    println!("dso_auto_set in logic mode: {c}");
    assert_eq!(code("dso_auto_set", json!({})), "invalidRequest");
    // ---- decoders ----
    assert_eq!(code("update_analyzer", json!({ "analyzerId": "no-such", "options": { "baudrate": 9600 } })), "decoderNotFound");
    assert_eq!(code("update_analyzer", json!({ "analyzerId": "no-such" })), "invalidRequest");
    assert_eq!(code("get_analyzer_state", json!({ "analyzerId": "no-such" })), "decoderNotFound");
    let uart = ok("add_analyzer", json!({ "analyzerName": "uart", "settings": { "options": { "baudrate": 115200 }, "channelMap": { "rx": 5 } } }));
    let id = uart["analyzerId"].as_str().unwrap().to_string();
    let waited = ok("wait_analyzers", json!({ "timeout_seconds": 100 }));
    assert_eq!(waited["analyzers"][0]["running"], false, "{waited}");
    assert_eq!(code("wait_analyzers", json!({ "timeout_seconds": "soon" })), "invalidRequest");
    let state = ok("get_analyzer_state", json!({ "analyzerId": id }));
    assert_eq!(state["analyzers"][0]["options"]["baudrate"], 115200, "{state}");
    assert_eq!(state["analyzers"][0]["channels"]["rx"], 5);
    let updated = ok("update_analyzer", json!({ "analyzerId": id, "options": { "baudrate": 57600 }, "channelMap": { "rx": 6 }, "label": "Console" }));
    assert_eq!(updated["analyzer"]["options"]["baudrate"], 57600, "{updated}");
    assert_eq!(updated["analyzer"]["channels"]["rx"], 6);
    assert_eq!(ok("get_analyzer_state", json!({ "analyzerId": id }))["analyzers"][0]["options"]["baudrate"], 57600, "the read tool agrees");
    ok("update_analyzer", json!({ "analyzerId": id, "options": { "baudrate": 115200 }, "channelMap": { "rx": 5 } }));
    assert_eq!(code("update_analyzer", json!({ "analyzerId": id, "options": { "baudrate": [1] } })), "invalidRequest");
    assert_eq!(code("update_analyzer", json!({ "analyzerId": id, "channelMap": { "rx": "five" } })), "invalidRequest");
    ok("wait_analyzers", json!({ "timeout_seconds": 100 }));
    // the decode range
    assert_eq!(ok("get_analyzer_state", json!({ "analyzerId": id }))["analyzers"][0]["range"], Value::Null);
    let ranged = ok("set_decode_range", json!({ "analyzerId": id, "start_sample": 0, "end_sample": 50000 }));
    assert_eq!(ranged["analyzer"]["range"], json!({ "start_sample": 0, "end_sample": 50000 }), "{ranged}");
    assert_eq!(ok("get_analyzer_state", json!({ "analyzerId": id }))["analyzers"][0]["range"]["end_sample"], 50000);
    assert_eq!(code("set_decode_range", json!({ "analyzerId": id, "start_sample": 9, "end_sample": 3 })), "invalidRequest");
    assert_eq!(code("set_decode_range", json!({ "analyzerId": id, "start_sample": 9 })), "invalidRequest");
    assert_eq!(code("set_decode_range", json!({ "analyzerId": "no-such" })), "decoderNotFound");
    assert!(ok("set_decode_range", json!({ "analyzerId": id }))["analyzer"]["range"].is_null(), "neither bound clears it");
    ok("wait_analyzers", json!({ "timeout_seconds": 100 }));
    // the annotation format
    assert_eq!(code("set_annotation_format", json!({ "analyzerId": id, "format": "roman" })), "invalidRequest");
    assert_eq!(code("set_annotation_format", json!({ "analyzerId": "no-such", "format": "hex" })), "decoderNotFound");
    let hex = ok("set_annotation_format", json!({ "analyzerId": id, "format": "hex" }));
    assert_eq!(hex["analyzer"]["format"], "hex", "{hex}");
    assert_eq!(ok("get_analyzer_state", json!({ "analyzerId": id }))["analyzers"][0]["format"], "hex");
    ok("wait_analyzers", json!({ "timeout_seconds": 100 }));
    // searching the annotations
    let first = ok("get_analyzer_results", json!({ "analyzerId": id, "maxCount": 3 }));
    assert!(first["total"].as_f64().unwrap() > 3.0, "{first}");
    let text = block_on(api::annotations(pxstudio_core::model::AnnotationQuery {
        instance_id: id.clone(),
        limit: Some(1),
        order: Some("time".into()),
        ..Default::default()
    }))
    .unwrap()
    .items[0]
        .texts
        .last()
        .cloned()
        .unwrap();
    let hits = ok("search_annotations", json!({ "analyzerId": id, "keyword": text, "limit": 5 }));
    assert!(hits["count"].as_u64().unwrap() >= 1 && hits["returned"].as_u64().unwrap() >= 1, "{hits}");
    assert!(hits["items"][0]["texts"].as_array().unwrap().iter().any(|t| t.as_str().unwrap().contains(text.as_str())));
    assert_eq!(ok("search_annotations", json!({ "analyzerId": id, "keyword": "no such annotation text 0123" }))["count"], 0);
    assert_eq!(code("search_annotations", json!({ "analyzerId": id, "keyword": "" })), "invalidRequest");
    assert_eq!(code("search_annotations", json!({ "analyzerId": id, "keyword": "a", "limit": 0 })), "invalidRequest");
    assert_eq!(code("search_annotations", json!({ "analyzerId": "no-such", "keyword": "a" })), "decoderNotFound");
    // exporting the protocol list
    let table = scratch("protocol.csv");
    let _ = std::fs::remove_file(&table);
    assert_eq!(code("export_protocol", json!({ "analyzerId": id, "path": "protocol.csv" })), "invalidRequest");
    assert_eq!(code("export_protocol", json!({ "analyzerId": "no-such", "path": path(&table) })), "decoderNotFound");
    assert!(!table.exists());
    let done = ok("export_protocol", json!({ "analyzerId": id, "path": path(&table), "format": "csv" }));
    assert!(done["bytes"].as_u64().unwrap() > 0 && std::fs::read_to_string(&table).unwrap().lines().count() > 3, "{done}");
    let (c, m) = err("export_protocol", json!({ "analyzerId": id, "path": path(&table) }));
    assert_eq!((c.as_str(), m.contains("file exists")), ("invalidRequest", true), "{m}");
    ok("export_protocol", json!({ "analyzerId": id, "path": path(&table), "overwrite": true }));
    // stacked decoders: eeprom24xx reads i2c
    let i2c = ok("add_analyzer", json!({ "analyzerName": "i2c", "settings": { "channelMap": { "sda": 0, "scl": 1 } } }));
    let i2c_id = i2c["analyzerId"].as_str().unwrap().to_string();
    ok("wait_analyzers", json!({ "timeout_seconds": 100 }));
    assert_eq!(code("add_stacked_analyzer", json!({ "analyzerId": "no-such", "analyzerName": "eeprom24xx" })), "decoderNotFound");
    assert_eq!(code("add_stacked_analyzer", json!({ "analyzerId": i2c_id, "analyzerName": "nosuch" })), "decoderNotFound");
    assert_eq!(code("add_stacked_analyzer", json!({ "analyzerId": i2c_id, "analyzerName": "uart" })), "invalidRequest", "uart does not read i2c");
    let stacked = ok("add_stacked_analyzer", json!({ "analyzerId": i2c_id, "analyzerName": "eeprom24xx" }));
    assert_eq!(stacked["analyzer"]["stack"].as_array().unwrap().len(), 1, "{stacked}");
    assert_eq!(stacked["analyzer"]["stack"][0]["decoder_id"], "eeprom24xx_c");
    let chip = ok("get_analyzer_state", json!({ "analyzerId": i2c_id }))["analyzers"][0]["stack"][0]["options"]["chip"].clone();
    let layer_options = block_on(api::available_decoders())
        .unwrap()
        .into_iter()
        .find(|d| d.id == "eeprom24xx_c")
        .unwrap()
        .options
        .into_iter()
        .find(|o| o.id == "chip")
        .expect("a chip option");
    let other = layer_options.values.iter().find(|v| Some(*v) != Some(&chip)).cloned().expect("another chip");
    let upd = ok("update_stacked_analyzer", json!({ "analyzerId": i2c_id, "index": 0, "options": { "chip": other } }));
    assert_eq!(upd["analyzer"]["stack"][0]["options"]["chip"], other, "{upd}");
    assert_eq!(ok("get_analyzer_state", json!({ "analyzerId": i2c_id }))["analyzers"][0]["stack"][0]["options"]["chip"], other);
    assert_eq!(code("update_stacked_analyzer", json!({ "analyzerId": i2c_id, "index": 5, "options": { "chip": other } })), "invalidRequest");
    assert_eq!(code("update_stacked_analyzer", json!({ "analyzerId": i2c_id, "index": 0 })), "invalidRequest");
    assert_eq!(code("remove_stacked_analyzer", json!({ "analyzerId": i2c_id, "index": 3 })), "invalidRequest");
    assert_eq!(code("remove_stacked_analyzer", json!({ "analyzerId": "no-such", "index": 0 })), "decoderNotFound");
    let removed = ok("remove_stacked_analyzer", json!({ "analyzerId": i2c_id, "index": 0 }));
    assert_eq!(removed["analyzer"]["stack"].as_array().unwrap().len(), 0, "{removed}");
    assert_eq!(ok("get_analyzer_state", json!({ "analyzerId": i2c_id }))["analyzers"][0]["stack"].as_array().unwrap().len(), 0);
    ok("remove_analyzer", json!({ "analyzerId": i2c_id }));
    // ---- searching the data ----
    assert_eq!(code("search_pattern", json!({ "pattern": "Z" })), "invalidRequest");
    assert_eq!(code("search_pattern", json!({})), "invalidRequest");
    let all = ok("search_pattern", json!({ "pattern": "C", "all": true, "limit": 5 }));
    assert_eq!(all["count"], 5, "{all}");
    assert_eq!(all["truncated"], true);
    let next = ok("search_pattern", json!({ "pattern": "C" }));
    assert_eq!((next["found"].clone(), next["sample"].clone()), (json!(true), all["hits"][0]["sample"].clone()), "{next}");
    let back = ok("search_pattern", json!({ "pattern": "C", "backward": true, "from_sample": all["hits"][3]["sample"] }));
    assert_eq!(back["sample"], all["hits"][2]["sample"], "{back}");
    let none = ok("search_pattern", json!({ "pattern": "C", "from_sample": 0, "backward": true }));
    assert_eq!(none["found"], false, "{none}");
    // ---- display options ----
    let d = ok("get_display_options", json!({}));
    assert_eq!(d["auto_scroll"], true);
    assert_eq!(code("set_display_options", json!({})), "invalidRequest");
    assert_eq!(code("set_display_options", json!({ "auto_scroll": "no" })), "invalidRequest");
    let set = ok("set_display_options", json!({ "auto_scroll": false, "used_abort_data": true }));
    assert_eq!((set["auto_scroll"].clone(), set["used_abort_data"].clone(), set["trig_pos_middle"].clone()), (json!(false), json!(true), d["trig_pos_middle"].clone()));
    assert_eq!(ok("get_display_options", json!({}))["auto_scroll"], false);
    ok("set_display_options", json!({ "auto_scroll": true, "used_abort_data": false }));
    assert_eq!(ok("get_display_options", json!({})), d, "back where it was");
    // ---- files: export_data, store_config, load_config ----
    let formats = ok("list_export_formats", json!({}));
    let all_formats = formats["formats"].as_array().unwrap();
    assert_eq!(formats["count"], all_formats.len());
    let csv = all_formats.iter().find(|f| f["id"] == "csv").expect("a csv format");
    assert!(csv["logic"] == true && csv["extensions"].as_array().unwrap().iter().any(|e| e == "csv"), "{csv}");
    let out = scratch("export.csv");
    let _ = std::fs::remove_file(&out);
    assert_eq!(code("export_data", json!({ "path": "export.csv" })), "invalidRequest");
    assert_eq!(code("export_data", json!({ "path": path(&out), "format": "no-such-format" })), "invalidRequest");
    assert_eq!(code("export_data", json!({ "path": path(&out), "start_sample": 9, "end_sample": 3 })), "invalidRequest");
    assert_eq!(code("export_data", json!({ "path": path(&scratch("no-dir").join("deeper").join("x.csv")) })), "invalidRequest");
    assert!(!out.exists(), "a refused export made nothing");
    let done = ok("export_data", json!({ "path": path(&out), "format": "csv", "start_sample": 0, "end_sample": 999, "channels": [0, 1], "wait": true }));
    assert!(done["bytes"].as_u64().unwrap() > 0 && out.is_file(), "{done}");
    let size = std::fs::metadata(&out).unwrap().len();
    let (c, m) = err("export_data", json!({ "path": path(&out), "format": "csv" }));
    assert_eq!((c.as_str(), m.contains("file exists")), ("invalidRequest", true), "{m}");
    assert_eq!(std::fs::metadata(&out).unwrap().len(), size, "a refused overwrite left the file alone");
    ok("export_data", json!({ "path": path(&out), "format": "csv", "channels": [0, 1], "overwrite": true, "wait": true }));
    assert!(std::fs::metadata(&out).unwrap().len() > size, "the whole capture is longer than 1000 samples");
    let dsc = scratch("session.dsc");
    let _ = std::fs::remove_file(&dsc);
    assert_eq!(code("store_config", json!({ "path": "session.dsc" })), "invalidRequest");
    ok("set_channel_config", json!({ "channel": 0, "name": "STORED" }));
    let stored = ok("store_config", json!({ "path": path(&dsc) }));
    assert!(dsc.is_file() && stored["status"] == "stored", "{stored}");
    assert_eq!(code("store_config", json!({ "path": path(&dsc) })), "invalidRequest", "file exists");
    ok("store_config", json!({ "path": path(&dsc), "overwrite": true }));
    ok("set_channel_config", json!({ "channel": 0, "name": "CHANGED" }));
    let loaded = ok("load_config", json!({ "path": path(&dsc) }));
    assert!(!loaded["applied"].as_array().unwrap().is_empty(), "{loaded}");
    assert_eq!(ok("get_channel_config", json!({ "channel": 0 }))["channels"][0]["name"], "STORED", "load_config restores what store_config wrote");
    assert_eq!(code("load_config", json!({ "path": path(&scratch("missing.dsc")) })), "invalidRequest");
    assert_eq!(code("load_config", json!({ "path": "session.dsc" })), "invalidRequest");
    let garbage = scratch("garbage.dsc");
    std::fs::write(&garbage, "not a session file").unwrap();
    let c = code("load_config", json!({ "path": path(&garbage) }));
    assert_ne!(c, "internalError");
    let default = ok("default_config", json!({}));
    assert!(default["applied"].is_array(), "{default}");
    assert!(!ok("get_analyzer_state", json!({}))["analyzers"].as_array().unwrap().iter().any(|a| a["analyzerId"] == id.as_str()), "the default configuration drops the analyzers you added");
    // ---- sessions ----
    let before = ok("list_sessions", json!({}));
    let first_id = before["sessions"].as_array().unwrap().iter().find(|s| s["active"] == true).unwrap()["session_id"].as_i64().unwrap();
    assert_eq!(code("activate_session", json!({ "id": 9999 })), "invalidRequest");
    assert_eq!(code("activate_session", json!({})), "invalidRequest");
    assert_eq!(code("create_session", json!({ "path": scratch("missing.dsl").to_str().unwrap() })), "invalidRequest");
    assert_eq!(code("create_session", json!({ "path": "relative.dsl" })), "invalidRequest");
    let created = ok("create_session", json!({}));
    let second_id = created["session_id"].as_i64().unwrap();
    assert_ne!(second_id, first_id);
    let active: Vec<i64> = created["sessions"].as_array().unwrap().iter().filter(|s| s["active"] == true).map(|s| s["session_id"].as_i64().unwrap()).collect();
    assert_eq!(active, [second_id], "the new session is the active one: {created}");
    assert_eq!(ok("list_sessions", json!({}))["count"].as_u64().unwrap(), before["count"].as_u64().unwrap() + 1);
    // session_id switches back first, as a click on the tab does.
    ok("get_sample_config", json!({ "session_id": first_id }));
    let now = ok("list_sessions", json!({}));
    assert_eq!(now["sessions"].as_array().unwrap().iter().find(|s| s["active"] == true).unwrap()["session_id"], first_id);
    assert_eq!(code("get_sample_config", json!({ "session_id": 9999 })), "invalidRequest");
    assert_eq!(code("get_sample_config", json!({ "session_id": "one" })), "invalidRequest");
    let switched = ok("activate_session", json!({ "id": second_id }));
    assert_eq!(switched["sessions"].as_array().unwrap().iter().find(|s| s["active"] == true).unwrap()["session_id"], second_id);
    // The session of a saved capture opens as a new tab, with its data.
    ok("activate_session", json!({ "id": first_id }));
    capture(false);
    let dsl = scratch("session.dsl");
    let _ = std::fs::remove_file(&dsl);
    ok("save_capture", json!({ "filepath": path(&dsl) }));
    let opened = ok("create_session", json!({ "path": path(&dsl) }));
    let file_session = opened["sessions"].as_array().unwrap().iter().find(|s| s["session_id"] == opened["session_id"]).unwrap().clone();
    assert_eq!((file_session["kind"].clone(), file_session["have_data"].clone()), (file_session["kind"].clone(), json!(true)), "{opened}");
    block_on(async {
        api::close_session(opened["session_id"].as_i64().unwrap() as i32).await.unwrap();
        api::close_session(second_id as i32).await.unwrap();
    });
    // ---- the oscilloscope: work mode, vertical settings, trigger, measurements, functions ----
    let dso = ok("set_sample_config", json!({ "work_mode": "dso" }));
    assert_eq!(dso["work_mode"], "dso", "{dso}");
    assert_eq!(ok("get_sample_config", json!({}))["work_mode"], "dso");
    assert_eq!(ok("get_sample_config", json!({}))["work_modes"].as_array().unwrap().len() >= 2, true);
    block_on(pxstudio_core::core::delay(300));
    let timebase = ok("get_sample_config", json!({}))["timebases_ns"][3].as_u64().expect("a timebase");
    assert_eq!(ok("set_sample_config", json!({ "timebase_ns": timebase }))["timebase_ns"], timebase);
    let channels = ok("get_channel_config", json!({ "channel": 0 }));
    let ch = &channels["channels"][0];
    assert_eq!(ch["type"], "dso", "{channels}");
    let vdiv = ch["vdivs_mv"].as_array().unwrap().iter().find(|v| *v != &ch["vdiv_mv"]).expect("another vdiv").clone();
    let set = ok("set_channel_config", json!({ "channel": 0, "vdiv_mv": vdiv, "coupling": "ac" }));
    assert_eq!((set["channel"]["vdiv_mv"].clone(), set["channel"]["coupling"].clone()), (vdiv.clone(), json!("ac")), "{set}");
    assert_eq!(ok("get_channel_config", json!({ "channel": 0 }))["channels"][0]["coupling"], "ac");
    ok("set_channel_config", json!({ "channel": 0, "coupling": "dc" }));
    assert_eq!(code("set_channel_config", json!({ "channel": 0, "vdiv_mv": 7 })), "invalidRequest", "not one of the device's values");
    let before = ok("get_trigger", json!({}))["dso"].clone();
    let level_want = before["level"].as_f64().unwrap() + if before["level"].as_f64().unwrap() + 5000.0 <= before["level_max"].as_f64().unwrap() { 5000.0 } else { -5000.0 };
    let t = ok("set_dso_trigger", json!({ "slope": "falling", "source": "ch1", "position": 40, "level": level_want }));
    assert_eq!((t["dso"]["slope"].clone(), t["dso"]["source"].clone(), t["dso"]["position"].clone()), (json!("falling"), json!("ch1"), json!(40)), "{t}");
    let read = ok("get_trigger", json!({}));
    assert_eq!(read["dso"]["slope"], "falling");
    assert!((read["dso"]["level"].as_f64().unwrap() - level_want).abs() <= 800.0, "{read}");
    assert_eq!(code("set_dso_trigger", json!({ "level": 1.0e9 })), "invalidRequest");
    ok("set_dso_trigger", json!({ "source": "auto", "slope": "rising" }));
    capture(true);
    let measurements = ok("get_dso_measurements", json!({}));
    assert!(measurements["count"].as_u64().unwrap() > 0, "{measurements}");
    assert!(measurements["measurements"].as_array().unwrap().iter().any(|m| m["kind"] == "peak_to_peak" && m["channel"] == 0), "{measurements}");
    let y = ok("add_y_cursor", json!({ "channel": 0, "volts": 0.5 }));
    let y_key = y["key"].as_u64().unwrap();
    assert_eq!(y["y_cursors"][0]["volts"], 0.5, "{y}");
    assert_eq!(ok("move_y_cursor", json!({ "key": y_key, "volts": 1.25 }))["y_cursors"][0]["volts"], 1.25);
    assert_eq!(ok("get_view", json!({}))["y_cursors"][0]["volts"], 1.25);
    assert_eq!(code("move_y_cursor", json!({ "key": y_key + 99, "volts": 1.0 })), "invalidRequest");
    assert_eq!(code("remove_y_cursor", json!({ "key": y_key + 99 })), "invalidRequest");
    ok("add_y_cursor", json!({ "channel": 0, "volts": -0.5 }));
    assert_eq!(ok("remove_y_cursor", json!({ "key": y_key }))["y_cursors"].as_array().unwrap().len(), 1);
    assert_eq!(ok("clear_y_cursors", json!({}))["y_cursors"].as_array().unwrap().len(), 0);
    assert_eq!(code("dso_auto_set", json!({ "channel": 0 })), "captureNotStarted");
    block_on(api::start_capture(false)).unwrap();
    for _ in 0..100 {
        if block_on(api::capture_status()).unwrap().have_data {
            break;
        }
        block_on(pxstudio_core::core::delay(100));
    }
    assert_eq!(ok("dso_auto_set", json!({ "channel": 0 }))["status"], "started");
    block_on(api::stop_capture()).unwrap();
    block_on(api::wait_for_capture(TIMEOUT)).unwrap();
    block_on(pxstudio_core::core::delay(500));
    // functions
    let f = ok("get_functions", json!({}));
    assert!(f["math"]["available"] == true && f["fft"]["available"] == true, "{f}");
    assert_eq!(f["math"]["enabled"], false);
    assert_eq!(code("set_math", json!({})), "invalidRequest");
    assert_eq!(code("set_math", json!({ "op": "pow" })), "invalidRequest");
    assert_eq!(code("set_math", json!({ "sources": [0] })), "invalidRequest");
    let math = ok("set_math", json!({ "enabled": true, "op": "sub", "sources": [0, 1] }));
    assert_eq!((math["math"]["enabled"].clone(), math["math"]["op"].clone(), math["math"]["sources"].clone()), (json!(true), json!("sub"), json!([0, 1])), "{math}");
    assert_eq!(ok("get_functions", json!({}))["math"]["op"], "sub");
    ok("set_math", json!({ "enabled": false }));
    assert_eq!(code("set_fft", json!({})), "invalidRequest");
    assert_eq!(code("set_fft", json!({ "window": "triangle" })), "invalidRequest");
    assert_eq!(code("set_fft", json!({ "length": 3 })), "invalidRequest");
    let length = f["fft"]["lengths"][0].clone();
    let fft = ok("set_fft", json!({ "enabled": true, "length": length, "window": "hann", "dc_ignored": false, "y_mode": "dbv", "dbv_range": 150 }));
    let state = &fft["fft"];
    assert_eq!((state["enabled"].clone(), state["window"].clone(), state["y_mode"].clone(), state["length"].clone()), (json!(true), json!("hann"), json!("dbv"), length), "{fft}");
    assert_eq!(ok("get_functions", json!({}))["fft"]["window"], "hann");
    ok("set_fft", json!({ "enabled": false }));
    assert_eq!(code("set_xy", json!({})), "invalidRequest");
    assert_eq!(code("set_xy", json!({ "x": 9 })), "channelNotFound");
    let xy = ok("set_xy", json!({ "enabled": true, "x": 0, "y": 1 }));
    assert_eq!((xy["xy"]["enabled"].clone(), xy["xy"]["y"].clone()), (json!(true), json!(1)), "{xy}");
    assert_eq!(ok("get_functions", json!({}))["xy"]["enabled"], true);
    ok("set_xy", json!({ "enabled": false }));
    ok("set_sample_config", json!({ "work_mode": "logic" }));
    assert_eq!(ok("get_sample_config", json!({}))["work_mode"], "logic");
}
