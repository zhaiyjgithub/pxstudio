//! The waveform analysis tools and the job tools on the demo device (design §6.7): each
//! analysis once on a real capture, compared with what `read_edges` / `count_edges` say; the
//! error codes; a scan as a job, cancelled; and other calls staying fast while a scan runs.
//! One test, because the core is one per process.
use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
use futures_executor::block_on;
use pxstudio_core::{
    api,
    mcp::tools::{self, analysis},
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
/// Every edge sample of `channel`, read through the data tool.
fn edges(channel: i32, last: u64) -> Vec<(u64, bool)> {
    let mut all = Vec::new();
    let mut from = 0;
    loop {
        let page = ok("read_edges", json!({ "channel": channel, "start_sample": from, "end_sample": last, "limit": 10_000 }));
        for e in page["edges"].as_array().unwrap() {
            all.push((e["sample"].as_u64().unwrap(), e["level"].as_bool().unwrap()));
        }
        if page["truncated"] == false {
            return all;
        }
        from = page["next_start_sample"].as_u64().unwrap();
    }
}
/// The delay of each `from` edge to the next `to` edge before the next `from` edge, by brute force.
fn brute_delays(from: &[(u64, bool)], to: &[(u64, bool)]) -> Vec<u64> {
    let mut out = Vec::new();
    for (i, &(f, _)) in from.iter().enumerate() {
        let next_from = from.get(i + 1).map_or(u64::MAX, |x| x.0);
        if let Some(&(t, _)) = to.iter().find(|&&(t, _)| t >= f) {
            if t < next_from {
                out.push(t - f);
            }
        }
    }
    out
}
fn wait_job(id: &str) -> Value {
    ok("get_job", json!({ "job_id": id, "wait_seconds": 120 }))
}
/// The slowest of `n` calls of `name`, in seconds.
fn slowest(n: usize, name: &str, args: &Value) -> f64 {
    (0..n)
        .map(|_| {
            let t = Instant::now();
            let o = run(name, args.clone());
            assert_eq!(o.error_code, None, "{name}: {}", o.result);
            t.elapsed().as_secs_f64()
        })
        .fold(0.0, f64::max)
}
#[test]
fn the_analysis_tools_on_the_demo_device() {
    // ---- no device, no capture ----
    if block_on(api::current_device()).unwrap().is_none() {
        assert_eq!(code("analyze_signal", json!({ "channels": [0] })), "missingDevice");
        assert_eq!(code("analyze_dso", json!({ "channel": 0 })), "missingDevice");
        assert_eq!(code("locate", json!({ "start_sample": 0 })), "missingDevice");
    }
    let devices = block_on(api::devices()).unwrap();
    let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo device");
    block_on(api::open_device(demo.id.clone())).expect("open the demo");
    assert_eq!(code("analyze_signal", json!({ "channels": [0] })), "noData");
    assert_eq!(code("find_glitches", json!({ "channel": 0, "max_width_ns": 5 })), "noData");
    assert_eq!(code("locate", json!({ "start_sample": 0 })), "noData");
    assert_eq!(code("analyze_dso", json!({ "channel": 0 })), "channelNotFound");
    assert_eq!(code("analyze_protocol", json!({ "analyzer_id": "nope" })), "decoderNotFound");
    // ---- jobs that do not exist ----
    assert_eq!(code("get_job", json!({ "job_id": "job-999" })), "invalidRequest");
    assert_eq!(code("cancel_job", json!({ "job_id": "job-999" })), "invalidRequest");
    assert_eq!(code("get_job", json!({})), "invalidRequest");
    // ---- capture ----
    block_on(api::set_demo_pattern("protocol".into())).expect("pattern");
    block_on(api::start_capture(false)).expect("start");
    let status = block_on(api::wait_for_capture(TIMEOUT)).expect("capture ends");
    assert!(status.have_data);
    let n = status.samples as u64;
    let last = n - 1;
    let mut counts: Vec<(i32, u64)> = (0..8).map(|c| (c, block_on(api::count_edges(c, 0, last)).unwrap().total as u64)).collect();
    counts.sort_by_key(|&(_, t)| std::cmp::Reverse(t));
    let ((a, total_a), (b, _)) = (counts[0], counts[1]);
    assert!(total_a > 20, "{counts:?}");
    let want = block_on(api::count_edges(a, 0, last)).unwrap();
    // ---- analyze_signal ----
    let s = ok("analyze_signal", json!({ "channels": [a, b] }));
    assert_eq!((s["total"].clone(), s["truncated"].clone(), s["sample_rate"].clone()), (json!(2), json!(false), json!(status.sample_rate)));
    let sa = &s["channels"][0];
    assert_eq!(sa["channel"], a);
    assert_eq!(sa["edges"], total_a);
    assert_eq!((sa["rising"].clone(), sa["falling"].clone()), (json!(want.rising as u64), json!(want.falling as u64)));
    assert_eq!(sa["samples"], n);
    let duty = sa["duty_cycle"].as_f64().unwrap();
    assert!(duty > 0.0 && duty < 1.0, "{duty}");
    let pulses: u64 = sa["pulse_histogram"].as_array().unwrap().iter().map(|b| b["count"].as_u64().unwrap()).sum();
    assert_eq!(pulses, total_a - 1, "every complete pulse is in a bin");
    assert_eq!(sa["pulse_histogram"].as_array().unwrap().len(), 16);
    let period = &sa["period_s"];
    assert!(period["min_s"].as_f64().unwrap() <= period["mean_s"].as_f64().unwrap());
    assert!(period["mean_s"].as_f64().unwrap() <= period["max_s"].as_f64().unwrap());
    assert!((sa["frequency_hz"].as_f64().unwrap() * period["mean_s"].as_f64().unwrap() - 1.0).abs() < 1e-9);
    assert!(sa["longest_idle"]["duration_s"].as_f64().unwrap() > 0.0);
    // A sub-range counts its own edges.
    let all = edges(a, last);
    let (lo, hi) = (all[3].0, all[9].0);
    let part = ok("analyze_signal", json!({ "channels": [a], "start_sample": lo, "end_sample": hi }));
    assert_eq!(part["channels"][0]["samples"], hi - lo + 1);
    assert_eq!(part["channels"][0]["edges"], 6, "the edge at the range start is the level, the 6 after it are edges");
    // ---- find_glitches ----
    let g = ok("find_glitches", json!({ "channel": a, "max_width_ns": 1e18 }));
    assert_eq!((g["total"].clone(), g["truncated"].clone()), (json!(total_a - 1), json!(total_a - 1 > 200)));
    let items = g["glitches"].as_array().unwrap();
    assert_eq!(items.len() as u64, (total_a - 1).min(200));
    assert!(items.windows(2).all(|w| w[0]["sample"].as_u64() < w[1]["sample"].as_u64()));
    let first = &items[0];
    assert_eq!(first["sample"], all[0].0);
    assert_eq!(first["width_samples"].as_u64().unwrap(), all[1].0 - all[0].0);
    assert_eq!(first["level"], all[0].1);
    let capped = ok("find_glitches", json!({ "channel": a, "max_width_ns": 1e18, "limit": 3 }));
    assert_eq!((capped["glitches"].as_array().unwrap().len(), capped["truncated"].clone(), capped["total"].clone()), (3, json!(true), json!(total_a - 1)));
    assert_eq!(ok("find_glitches", json!({ "channel": a, "max_width_ns": 0 }))["total"], 0);
    // ---- find_stalls ----
    let st = ok("find_stalls", json!({ "channel": a, "min_duration_ns": 0 }));
    assert_eq!(st["total"], total_a + 1, "every stretch, the two at the ends included");
    assert_eq!(st["stalls"][0]["open_start"], true);
    let longest = sa["longest_idle"]["duration_s"].as_f64().unwrap();
    let ns_longest = longest * 1e9;
    let one = ok("find_stalls", json!({ "channel": a, "min_duration_ns": ns_longest * 0.999 }));
    assert!(one["total"].as_u64().unwrap() >= 1);
    assert_eq!(ok("find_stalls", json!({ "channel": a, "min_duration_ns": ns_longest * 1.01 }))["total"], 0);
    // ---- find_jitter ----
    let j = ok("find_jitter", json!({ "channel": a, "tolerance_percent": 0 }));
    assert_eq!(j["period_s"]["count"].as_u64().unwrap() + 1, want_edges(&all, j["edge"].as_str().unwrap()));
    assert!(j["peak_to_peak_s"].as_f64().unwrap() >= 0.0);
    let loose = ok("find_jitter", json!({ "channel": a, "tolerance_percent": 100000 }));
    assert_eq!(loose["total"], 0);
    // ---- measure_delay ----
    let from_edges = all.iter().filter(|e| e.1).count();
    let to = edges(b, last);
    let d = ok("measure_delay", json!({ "from_channel": a, "from_edge": "rising", "to_channel": b, "to_edge": "any", "limit": 5 }));
    let rising: Vec<_> = all.iter().copied().filter(|e| e.1).collect();
    let brute = brute_delays(&rising, &to);
    assert_eq!(d["from_edges"], from_edges);
    assert_eq!(d["matched"], brute.len() as u64);
    assert_eq!(d["unmatched"].as_u64().unwrap() as usize, from_edges - brute.len());
    let rate = status.sample_rate;
    if let Some(max) = brute.iter().max() {
        assert!((d["delay_s"]["max_s"].as_f64().unwrap() - *max as f64 / rate).abs() < 1e-12, "{d}");
        assert_eq!(d["worst"].as_array().unwrap().len(), brute.len().min(5));
        assert!((d["worst"][0]["delay_s"].as_f64().unwrap() - *max as f64 / rate).abs() < 1e-12);
    }
    assert!(d["worst"].as_array().unwrap().windows(2).all(|w| w[0]["delay_s"].as_f64() >= w[1]["delay_s"].as_f64()));
    // ---- check_setup_hold ----
    let none = ok("check_setup_hold", json!({ "clock_channel": a, "data_channel": b, "setup_ns": 0, "hold_ns": 0 }));
    assert_eq!(none["clock_edges"], from_edges);
    assert_eq!((none["violation_count"].clone(), none["passed"].clone()), (json!(0), json!(from_edges)));
    let strict = ok("check_setup_hold", json!({ "clock_channel": a, "data_channel": b, "setup_ns": 1e15, "hold_ns": 1e15, "limit": 4 }));
    let v = strict["violation_count"].as_u64().unwrap();
    assert_eq!(strict["passed"].as_u64().unwrap() + v, from_edges as u64);
    assert!(v > 0 && strict["violations"].as_array().unwrap().len() as u64 == v.min(4));
    // ---- estimate_baud_rate ----
    let baud = ok("estimate_baud_rate", json!({ "channel": a }));
    assert!(baud["estimate"].is_object() || baud["estimate"].is_null(), "{baud}");
    if baud["estimate"].is_object() {
        assert!(baud["estimate"]["baud"].as_f64().unwrap() > 0.0);
        assert!((0.0..=1.0).contains(&baud["estimate"]["confidence"].as_f64().unwrap()));
    }
    // ---- locate ----
    let located = ok("locate", json!({ "start_sample": 100, "end_sample": 2000, "add_cursors": true }));
    assert_eq!(located["cursor_keys"].as_array().unwrap().len(), 2);
    let view = block_on(api::view_state()).unwrap();
    let cursor_samples: Vec<f64> = view.cursors.iter().map(|c| c.sample).collect();
    assert!(cursor_samples.contains(&100.0) && cursor_samples.contains(&2000.0), "{cursor_samples:?}");
    assert_eq!(located["view"]["cursors"].as_array().unwrap().len(), view.cursors.len());
    assert!(located["view"]["offset_samples"].as_f64().unwrap() <= 100.0);
    block_on(api::clear_cursors()).unwrap();
    let one = ok("locate", json!({ "start_sample": 500, "add_cursors": true }));
    assert_eq!(one["cursor_keys"].as_array().unwrap().len(), 1);
    block_on(api::clear_cursors()).unwrap();
    assert!(block_on(api::view_state()).unwrap().cursors.is_empty());
    let plain = ok("locate", json!({ "start_sample": 100, "end_sample": 200 }));
    assert_eq!(plain["cursor_keys"].as_array().unwrap().len(), 0);
    assert!(block_on(api::view_state()).unwrap().cursors.is_empty());
    assert_eq!(code("locate", json!({ "start_sample": n })), "invalidRequest");
    assert_eq!(code("locate", json!({ "start_sample": 10, "end_sample": 9 })), "invalidRequest");
    assert_eq!(code("locate", json!({})), "invalidRequest");
    // ---- analyze_protocol ----
    let added = ok("add_analyzer", json!({ "analyzerName": "uart", "settings": { "options": { "baudrate": 115200 }, "channelMap": { "rx": 5 } } }));
    let id = added["analyzerId"].as_str().expect("an analyzer id").to_string();
    block_on(api::wait_for_decoders(TIMEOUT)).expect("decoding ends");
    let p = ok("analyze_protocol", json!({ "analyzer_id": id }));
    assert_eq!(p["analyzer_id"], id.as_str());
    let annotations = p["annotation_count"].as_u64().unwrap();
    assert!(annotations > 5, "{p}");
    let rows = p["rows"].as_array().unwrap();
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|r| r["title"].is_string() && r["count"].is_number() && r["error_row"].is_boolean()));
    assert_eq!(p["frame_gaps"]["annotations_scanned"], annotations);
    assert_eq!(p["frame_gaps"]["scan_truncated"], false);
    assert!(p["error_annotation_count"].as_u64().unwrap() >= p["error_annotations"].as_array().unwrap().len() as u64);
    assert_eq!(code("analyze_protocol", json!({ "analyzer_id": "nope" })), "decoderNotFound");
    assert_eq!(code("analyze_protocol", json!({})), "invalidRequest");
    // ---- errors ----
    for (tool, args) in [
        ("analyze_signal", json!({ "channels": [99] })),
        ("find_glitches", json!({ "channel": 99, "max_width_ns": 5 })),
        ("find_stalls", json!({ "channel": 99, "min_duration_ns": 5 })),
        ("find_jitter", json!({ "channel": 99 })),
        ("measure_delay", json!({ "from_channel": a, "to_channel": 99 })),
        ("check_setup_hold", json!({ "clock_channel": 99, "data_channel": a, "setup_ns": 1, "hold_ns": 1 })),
        ("estimate_baud_rate", json!({ "channel": 99 })),
    ] {
        assert_eq!(code(tool, args.clone()), "channelNotFound", "{tool}");
        let mut late = args.clone();
        late["channel"] = json!(a);
        late["channels"] = json!([a]);
        late["from_channel"] = json!(a);
        late["to_channel"] = json!(b);
        late["clock_channel"] = json!(a);
        late["data_channel"] = json!(b);
        late["end_sample"] = json!(n);
        assert_eq!(code(tool, late), "invalidRequest", "{tool} past the end");
    }
    assert_eq!(code("analyze_signal", json!({ "channels": [a], "limit": 0 })), "invalidRequest");
    assert_eq!(code("analyze_signal", json!({ "channels": [a], "limit": 2001 })), "invalidRequest");
    assert_eq!(code("analyze_signal", json!({ "channels": [] })), "invalidRequest");
    assert_eq!(code("analyze_signal", json!({ "channels": [a], "start_sample": 10, "end_sample": 9 })), "invalidRequest");
    assert_eq!(code("analyze_signal", json!({ "channels": [a], "session_id": 999 })), "invalidRequest");
    // ---- a job: the same result as the scan run in line ----
    let inline = ok("analyze_signal", json!({ "channels": [a, b] }));
    let started = ok("analyze_signal", json!({ "channels": [a, b], "background": true }));
    let id = started["job_id"].as_str().expect("a job id").to_string();
    assert_eq!(started["state"], "running");
    let done = wait_job(&id);
    assert_eq!(done["state"], "done", "{done}");
    assert_eq!(done["progress"], 1.0);
    assert_eq!(done["result"], inline);
    let again = ok("cancel_job", json!({ "job_id": id }));
    assert_eq!((again["cancelled"].clone(), again["state"].clone()), (json!(false), json!("done")), "a finished job stays done");
    // A scan the threshold calls long is a job without asking.
    analysis::TEST_JOB_EDGES.store(1, Ordering::Relaxed);
    let auto = ok("find_glitches", json!({ "channel": a, "max_width_ns": 1e18 }));
    analysis::TEST_JOB_EDGES.store(0, Ordering::Relaxed);
    let auto_id = auto["job_id"].as_str().expect("long scans become jobs").to_string();
    assert!(auto["estimated_edges"].as_f64().unwrap() > 1.0);
    let auto_done = wait_job(&auto_id);
    assert_eq!(auto_done["result"]["total"], total_a - 1);
    // A wrong channel never gets as far as a job.
    assert_eq!(code("find_glitches", json!({ "channel": 99, "max_width_ns": 5, "background": true })), "channelNotFound");
    // ---- a slow job: cancel it, and see other calls stay quick while it runs ----
    analysis::TEST_CHUNK.store(2, Ordering::Relaxed);
    analysis::TEST_CHUNK_PAUSE_MS.store(25, Ordering::Relaxed);
    let slow = ok("analyze_signal", json!({ "channels": [a], "background": true }));
    let slow_id = slow["job_id"].as_str().unwrap().to_string();
    let t = Instant::now();
    let mut progress = 0.0;
    while progress == 0.0 && t.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(50));
        let info = ok("get_job", json!({ "job_id": slow_id }));
        assert_eq!(info["state"], "running", "{info}");
        progress = info["progress"].as_f64().unwrap();
    }
    assert!(progress > 0.0 && progress < 1.0, "progress {progress}");
    // While it scans: MCP calls from several threads, a UI-style call and a second job's start.
    let workers: Vec<_> = (0..4)
        .map(|i| {
            std::thread::spawn(move || match i {
                0 => slowest(10, "read_edges", &json!({ "channel": a, "limit": 100 })),
                1 => slowest(10, "count_edges", &json!({ "channel": b })),
                2 => slowest(10, "get_job", &json!({ "job_id": "job-1" })),
                _ => (0..10)
                    .map(|_| {
                        let t = Instant::now();
                        block_on(api::view_state()).unwrap();
                        t.elapsed().as_secs_f64()
                    })
                    .fold(0.0, f64::max),
            })
        })
        .collect();
    let worst = workers.into_iter().map(|w| w.join().unwrap()).fold(0.0, f64::max);
    assert!(worst < 2.0, "another call took {worst} s while a scan ran");
    let info = ok("get_job", json!({ "job_id": slow_id }));
    assert_eq!(info["state"], "running", "the scan still runs after the other calls: {info}");
    let cancelled = ok("cancel_job", json!({ "job_id": slow_id }));
    assert_eq!((cancelled["cancelled"].clone(), cancelled["state"].clone()), (json!(true), json!("cancelled")), "{cancelled}");
    assert_eq!(ok("get_job", json!({ "job_id": slow_id }))["state"], "cancelled");
    // Four at once, a fifth refused, cancelling one makes room.
    let four: Vec<String> = (0..4)
        .map(|_| ok("find_stalls", json!({ "channel": a, "min_duration_ns": 1, "background": true }))["job_id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(code("find_stalls", json!({ "channel": a, "min_duration_ns": 1, "background": true })), "sessionBusy");
    ok("cancel_job", json!({ "job_id": four[0] }));
    let fifth = ok("find_stalls", json!({ "channel": a, "min_duration_ns": 1, "background": true }));
    let fifth_id = fifth["job_id"].as_str().unwrap().to_string();
    for id in four.iter().skip(1).chain(std::iter::once(&fifth_id)) {
        assert_eq!(ok("cancel_job", json!({ "job_id": id }))["cancelled"], true);
    }
    analysis::TEST_CHUNK.store(0, Ordering::Relaxed);
    analysis::TEST_CHUNK_PAUSE_MS.store(0, Ordering::Relaxed);
    // The core is still ours after the cancelled scans.
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(ok("count_edges", json!({ "channel": a }))["total"], total_a);
    // ---- an oscilloscope ----
    block_on(api::set_work_mode(WorkMode::Dso)).expect("dso mode");
    assert_eq!(code("analyze_dso", json!({ "channel": 0 })), "noData");
    block_on(api::start_capture(false)).expect("dso capture");
    for _ in 0..100 {
        if block_on(api::capture_status()).unwrap().have_data {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    block_on(api::stop_capture()).expect("stop");
    let status = block_on(api::wait_for_capture(TIMEOUT)).expect("dso capture ends");
    assert!(status.have_data);
    let dso = ok("analyze_dso", json!({ "channel": 0 }));
    let samples = dso["samples"].as_u64().unwrap();
    assert_eq!(dso["exact"], samples <= 1_000_000, "{dso}");
    assert!(dso["vpp_mv"].as_f64().unwrap() > 0.0, "{dso}");
    assert!(dso["min_mv"].as_f64().unwrap() <= dso["mean_mv"].as_f64().unwrap() && dso["mean_mv"].as_f64().unwrap() <= dso["max_mv"].as_f64().unwrap());
    assert!(dso["rms_mv"].as_f64().unwrap() >= 0.0);
    // The statistics agree with the points read through read_samples.
    let short = ok("analyze_dso", json!({ "channel": 0, "start_sample": 10, "end_sample": 1033, "peaks": 3 }));
    assert_eq!((short["exact"].clone(), short["points"].clone()), (json!(true), json!(1024)));
    let read = ok("read_samples", json!({ "channels": [0], "start_sample": 10, "end_sample": 1033, "max_points": 4096 }));
    let points = read["channels"][0]["points"].as_array().unwrap();
    let values: Vec<f64> = points.iter().map(|p| p["avg"].as_f64().unwrap()).collect();
    let (lo, hi) = (values.iter().copied().fold(f64::MAX, f64::min), values.iter().copied().fold(f64::MIN, f64::max));
    assert!((short["min_mv"].as_f64().unwrap() - lo).abs() < 1e-9 && (short["max_mv"].as_f64().unwrap() - hi).abs() < 1e-9);
    assert!((short["vpp_mv"].as_f64().unwrap() - (hi - lo)).abs() < 1e-9);
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    assert!((short["mean_mv"].as_f64().unwrap() - mean).abs() < 1e-6);
    assert!(short["fft_peaks"].as_array().unwrap().len() <= 3);
    assert_eq!(ok("analyze_dso", json!({ "channel": 0, "start_sample": 10, "end_sample": 1033, "peaks": 0 }))["fft_peaks"], json!([]));
    assert_eq!(code("analyze_dso", json!({ "channel": 99 })), "channelNotFound");
    assert_eq!(code("analyze_dso", json!({ "channel": 0, "end_sample": samples })), "invalidRequest");
    assert_eq!(code("analyze_signal", json!({ "channels": [0] })), "channelNotFound");
    block_on(api::set_work_mode(WorkMode::Logic)).unwrap();
}
/// How many edges of the direction `edge` (`rising` or `falling`) `all` holds.
fn want_edges(all: &[(u64, bool)], edge: &str) -> u64 {
    all.iter().filter(|e| e.1 == (edge == "rising")).count() as u64
}
