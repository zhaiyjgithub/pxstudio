//! The data reading tools on the demo device (design §6.4): `read_edges`,
//! `read_samples` and `count_edges`. Pages joined equal one full read, the
//! edge counts agree with `api::count_edges`, and the errors are the right
//! codes. One test, because the core is one per process.
use futures_executor::block_on;
use pxstudio_core::{
    api,
    mcp::tools,
    model::WorkMode,
};
use serde_json::{Value, json};
const TIMEOUT: u64 = 60_000;
fn run(name: &str, args: Value) -> tools::Outcome {
    tools::call(tools::registry(), name, Some(&args))
}
fn ok(name: &str, args: Value) -> Value {
    let o = run(name, args.clone());
    assert_eq!(o.error_code, None, "{name} {args}: {}", o.result);
    o.result["structuredContent"].clone()
}
fn code(name: &str, args: Value) -> String {
    let o = run(name, args.clone());
    o.error_code.unwrap_or_else(|| panic!("{name} {args} succeeded: {}", o.result)).to_string()
}
/// Every edge of `channel` over `start..=end`, read `limit` at a time by following `next_start_sample`.
fn paged_edges(channel: i32, start: u64, end: u64, limit: u64) -> (Vec<Value>, usize) {
    let mut edges = Vec::new();
    let mut from = start;
    let mut pages = 0;
    loop {
        let page = ok("read_edges", json!({ "channel": channel, "start_sample": from, "end_sample": end, "limit": limit }));
        pages += 1;
        let got = page["edges"].as_array().unwrap();
        assert_eq!(page["returned"], got.len());
        assert!(got.len() as u64 <= limit);
        edges.extend(got.iter().cloned());
        if page["truncated"] == false {
            assert!(page["next_start_sample"].is_null());
            return (edges, pages);
        }
        assert_eq!(got.len() as u64, limit, "a truncated page is full");
        from = page["next_start_sample"].as_u64().expect("a cursor");
        assert!(pages < 100_000, "paging does not end");
    }
}
#[test]
fn the_data_tools_on_the_demo_device() {
    {
        // ---- no device (when the demo is not open at start) ----
        if block_on(api::current_device()).unwrap().is_none() {
            for tool in ["read_edges", "count_edges"] {
                assert_eq!(code(tool, json!({ "channel": 0 })), "missingDevice", "{tool}");
            }
            assert_eq!(code("read_samples", json!({ "channels": [0] })), "missingDevice");
        }
        let devices = block_on(api::devices()).unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo device");
        block_on(api::open_device(demo.id.clone())).expect("open the demo");
        // ---- a device but no capture ----
        assert_eq!(code("read_edges", json!({ "channel": 0 })), "noData");
        assert_eq!(code("count_edges", json!({ "channel": 0 })), "noData");
        assert_eq!(code("read_samples", json!({ "channels": [0] })), "noData");
        // ---- arguments the schema refuses ----
        assert_eq!(code("read_edges", json!({})), "invalidRequest");
        assert_eq!(code("read_edges", json!({ "channel": 0, "limit": 0 })), "invalidRequest");
        assert_eq!(code("read_edges", json!({ "channel": 0, "limit": 10_001 })), "invalidRequest");
        assert_eq!(code("read_edges", json!({ "channel": -1 })), "invalidRequest");
        assert_eq!(code("read_samples", json!({ "channels": [0], "max_points": 4097 })), "invalidRequest");
        assert_eq!(code("read_samples", json!({ "channels": [] })), "invalidRequest");
        // ---- capture ----
        block_on(api::set_demo_pattern("protocol".into())).expect("pattern");
        block_on(api::start_capture(false)).expect("start");
        let status = block_on(api::wait_for_capture(TIMEOUT)).expect("capture ends");
        assert!(status.have_data);
        let n = status.samples as u64;
        let last = n - 1;
        let mut busiest = (0, 0u64);
        for channel in 0..8 {
            let c = block_on(api::count_edges(channel, 0, last)).unwrap();
            if c.total as u64 > busiest.1 {
                busiest = (channel, c.total as u64);
            }
        }
        let (channel, total) = busiest;
        assert!(total > 20, "a channel with edges: {busiest:?}");
        // ---- read_edges: one read equals the pages, and the counts agree ----
        let full = ok("read_edges", json!({ "channel": channel, "limit": 10_000 }));
        assert_eq!(full["total"], total);
        assert_eq!(full["start_sample"], 0);
        assert_eq!(full["end_sample"], last);
        assert_eq!(full["sample_rate"], status.sample_rate);
        let all = full["edges"].as_array().unwrap().clone();
        assert_eq!(all.len() as u64, total.min(10_000));
        assert_eq!(full["truncated"], total > 10_000);
        assert!(all.windows(2).all(|w| w[0]["sample"].as_u64() < w[1]["sample"].as_u64()));
        assert!(all.windows(2).all(|w| w[0]["level"] != w[1]["level"]), "levels alternate");
        assert!(all.iter().all(|e| e["time_s"].as_f64().unwrap() > 0.0));
        let default_limit = ok("read_edges", json!({ "channel": channel }));
        assert_eq!(default_limit["returned"], total.min(1000));
        for limit in [1u64, 3, 7, total - 1, total, total + 1] {
            let (paged, pages) = paged_edges(channel, 0, last, limit);
            assert_eq!(paged, all, "limit {limit}");
            assert_eq!(pages as u64, if limit >= total { 1 } else { total.div_ceil(limit) }, "pages at limit {limit}");
        }
        // The second page starts where the cursor says; an edge at the cursor is not repeated or lost.
        let first_page = ok("read_edges", json!({ "channel": channel, "limit": 5 }));
        assert_eq!(first_page["next_start_sample"], all[5]["sample"]);
        assert_eq!(first_page["total"], total);
        // Sub-ranges: the edges inside, `total` of the range, the edge at the range start included.
        let a = all[3]["sample"].as_u64().unwrap();
        let b = all[9]["sample"].as_u64().unwrap();
        let part = ok("read_edges", json!({ "channel": channel, "start_sample": a, "end_sample": b }));
        assert_eq!(part["edges"].as_array().unwrap()[..], all[3..=9]);
        assert_eq!(part["total"], 7);
        let after = ok("read_edges", json!({ "channel": channel, "start_sample": a + 1, "end_sample": b }));
        assert_eq!(after["edges"].as_array().unwrap()[..], all[4..=9]);
        // ---- count_edges ----
        let counted = ok("count_edges", json!({ "channel": channel }));
        let want = block_on(api::count_edges(channel, 0, last)).unwrap();
        assert_eq!(counted["rising"], want.rising as u64);
        assert_eq!(counted["falling"], want.falling as u64);
        assert_eq!(counted["total"], total);
        let counted = ok("count_edges", json!({ "channel": channel, "start_sample": a, "end_sample": b }));
        assert_eq!(counted["total"], 7);
        let none = ok("count_edges", json!({ "channel": channel, "start_sample": 0, "end_sample": 0 }));
        assert_eq!(none["total"], 0);
        // ---- read_samples on a logic channel: runs, and the same edges ----
        let samples = ok("read_samples", json!({ "channels": [channel], "max_points": 4096 }));
        assert_eq!(samples["sample_count"], n);
        let entry = &samples["channels"][0];
        assert_eq!(entry["type"], "logic");
        let runs = entry["runs"].as_array().unwrap();
        assert_eq!(runs[0]["start_sample"], 0);
        if total < 4096 {
            assert_eq!(entry["truncated"], false);
            assert_eq!(runs.len() as u64, total + 1);
            for (run, edge) in runs[1..].iter().zip(&all) {
                assert_eq!(run["start_sample"], edge["sample"]);
                assert_eq!(run["level"], edge["level"]);
            }
        }
        let mut joined: Vec<Value> = Vec::new();
        let mut from = 0u64;
        loop {
            let page = ok("read_samples", json!({ "channels": [channel], "start_sample": from, "max_points": 6 }));
            let entry = &page["channels"][0];
            let got = entry["runs"].as_array().unwrap();
            assert!(got.len() <= 6);
            joined.extend(got.iter().cloned());
            if entry["truncated"] == false {
                break;
            }
            from = entry["next_start_sample"].as_u64().unwrap();
        }
        assert_eq!(joined.len() as u64, total + 1);
        let strip = |v: &Value| (v["start_sample"].clone(), v["level"].clone());
        for (run, edge) in joined[1..].iter().zip(&all) {
            assert_eq!(run["start_sample"], edge["sample"]);
        }
        assert_eq!(strip(&joined[0]).0, 0);
        // A range that starts mid-run begins with the level there.
        let mid = ok("read_samples", json!({ "channels": [channel], "start_sample": a + 1, "end_sample": b }));
        assert_eq!(mid["channels"][0]["runs"][0]["start_sample"], a + 1);
        assert_eq!(mid["channels"][0]["runs"][0]["level"], all[3]["level"]);
        // ---- out of range, bad channels ----
        assert_eq!(code("read_edges", json!({ "channel": channel, "end_sample": n })), "invalidRequest");
        assert_eq!(code("read_edges", json!({ "channel": channel, "start_sample": n })), "invalidRequest");
        assert_eq!(code("read_edges", json!({ "channel": channel, "start_sample": 10, "end_sample": 9 })), "invalidRequest");
        assert_eq!(code("count_edges", json!({ "channel": channel, "end_sample": n })), "invalidRequest");
        assert_eq!(code("read_samples", json!({ "channels": [channel], "end_sample": n + 5 })), "invalidRequest");
        assert_eq!(code("read_edges", json!({ "channel": 99 })), "channelNotFound");
        assert_eq!(code("count_edges", json!({ "channel": 99 })), "channelNotFound");
        assert_eq!(code("read_samples", json!({ "channels": [channel, 99] })), "channelNotFound");
        assert_eq!(code("read_edges", json!({ "channel": channel, "session_id": 999 })), "invalidRequest");
        // ---- an oscilloscope: a min/max envelope, and every sample when the range is short ----
        block_on(api::set_work_mode(WorkMode::Dso)).expect("dso mode");
        assert_eq!(code("read_samples", json!({ "channels": [0] })), "noData");
        assert_eq!(code("read_edges", json!({ "channel": 0 })), "channelNotFound");
        block_on(api::start_capture(false)).expect("dso capture");
        for _ in 0..100 {
            if block_on(api::capture_status()).unwrap().have_data {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        block_on(api::stop_capture()).expect("stop");
        let status = block_on(api::wait_for_capture(TIMEOUT)).expect("dso capture ends");
        assert!(status.have_data);
        let wave = ok("read_samples", json!({ "channels": [0], "max_points": 64 }));
        let entry = &wave["channels"][0];
        assert_eq!(entry["type"], "dso");
        assert_eq!(entry["unit"], "mV");
        let points = entry["points"].as_array().unwrap();
        let count = wave["sample_count"].as_u64().unwrap();
        let step = entry["samples_per_point"].as_u64().unwrap();
        assert!(points.len() <= 64 && points.len() as u64 == count.div_ceil(step), "{} points, step {step}", points.len());
        assert_eq!(step, count.div_ceil(64));
        for (i, p) in points.iter().enumerate() {
            assert_eq!(p["start_sample"], i as u64 * step);
            let (lo, hi, avg) = (p["min"].as_f64().unwrap(), p["max"].as_f64().unwrap(), p["avg"].as_f64().unwrap());
            assert!(lo <= avg + 1e-9 && avg <= hi + 1e-9, "{p}");
        }
        let short = ok("read_samples", json!({ "channels": [0], "start_sample": 10, "end_sample": 29, "max_points": 4096 }));
        let entry = &short["channels"][0];
        assert_eq!(entry["samples_per_point"], 1);
        let points = entry["points"].as_array().unwrap();
        assert_eq!(points.len(), 20);
        assert!(points.iter().all(|p| p["min"] == p["max"] && p["max"] == p["avg"]));
        let overall_min = points.iter().map(|p| p["min"].as_f64().unwrap()).fold(f64::MAX, f64::min);
        let coarse = ok("read_samples", json!({ "channels": [0], "start_sample": 10, "end_sample": 29, "max_points": 4 }));
        let coarse_points = coarse["channels"][0]["points"].as_array().unwrap();
        assert_eq!(coarse["channels"][0]["samples_per_point"], 5);
        assert_eq!(coarse_points.len(), 4);
        assert_eq!(coarse_points.iter().map(|p| p["min"].as_f64().unwrap()).fold(f64::MAX, f64::min), overall_min);
        block_on(api::set_work_mode(WorkMode::Logic)).unwrap();
        println!("data tools ok: channel {channel}, {total} edges");
    }
}
