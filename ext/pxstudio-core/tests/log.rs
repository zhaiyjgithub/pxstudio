//! The structured log on a real core in a temp folder: the file of this start
//! (name, first line, every line JSON), the core's own lines, the lines of
//! what is done (open the demo, a capture with its start and end), the
//! level, saving off and on, and clearing. One test, because the core is one
//! per process.
use futures_executor::block_on;
use pxstudio_core::{
    api,
    error::PxErrorCode,
    log::{self, Level},
    model::LogSettings,
};
use serde_json::Value;

const TIMEOUT: u64 = 60_000;

fn settings(level: i32, save_to_file: bool) -> LogSettings {
    LogSettings { level, save_to_file }
}

/// The lines of the file, each parsed as JSON.
fn lines(path: &str) -> Vec<Value> {
    log::flush();
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap_or_else(|e| panic!("not JSON ({e}): {l}")))
        .collect()
}

fn with_msg<'a>(lines: &'a [Value], msg: &str) -> Vec<&'a Value> {
    lines.iter().filter(|l| l["msg"] == msg).collect()
}

#[test]
fn structured_log_file() {
    let dir = std::env::temp_dir().join(format!("pxstudio-core-log-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // Read when the log starts, so before the first call.
    unsafe { std::env::set_var("PXSTUDIO_LOG_DIR", &dir) };
    block_on(async {
        // ---- the defaults: info, saved, a file of this start with its first line ----
        let o = api::log_options().await.unwrap();
        assert_eq!(o.level, 3);
        assert!(o.save_to_file);
        assert!(o.file_exists && o.file_size > 0.0, "{o:?}");
        let path = o.path.clone();
        assert!(path.starts_with(dir.to_str().unwrap()) && path.ends_with(".jsonl"), "{path}");
        let name = std::path::Path::new(&path).file_stem().unwrap().to_string_lossy().into_owned();
        // 2026-12-23T11-27-05: no colon, so it is a file name on every system.
        assert_eq!(name.len(), 19, "{name}");
        assert!(name.as_bytes()[10] == b'T' && !name.contains(':'), "{name}");
        let first = &lines(&path)[0];
        assert_eq!(first["msg"], "PXStudio started");
        assert_eq!(first["source"], "app");
        assert_eq!(first["level"], "info");
        assert!(first["ts"].as_str().unwrap().ends_with('Z'));
        assert!(first["log_dir"].as_str().unwrap().starts_with(dir.to_str().unwrap()));
        assert!(first["os"].is_string() && first["version"].is_string());

        // ---- bad levels are refused and change nothing ----
        for level in [-1, 6, 100] {
            let err = api::set_log_options(settings(level, true)).await.unwrap_err();
            assert_eq!(err.code, PxErrorCode::InvalidRequest, "level {level}");
        }
        assert_eq!(api::log_options().await.unwrap().level, 3);

        // ---- the core's own line at the new level, with its level and source ----
        api::set_log_options(settings(4, true)).await.unwrap();
        assert_eq!(api::log_options().await.unwrap().level, 4);
        let all = lines(&path);
        let set = with_msg(&all, "Set log level: 4");
        assert_eq!(set.len(), 1, "{all:#?}");
        assert_eq!(set[0]["source"], "core");
        assert_eq!(set[0]["level"], "info");
        assert_eq!(set[0]["module"], Value::Null);
        api::set_log_options(settings(3, true)).await.unwrap();

        // ---- what is done, and a capture with its start and end ----
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo device");
        api::open_device(demo.id.clone()).await.expect("open the demo");
        api::set_demo_pattern("protocol".into()).await.expect("pattern");
        api::start_capture(false).await.expect("start");
        let status = api::wait_for_capture(TIMEOUT).await.expect("capture ends");
        assert!(status.have_data);
        // The end is logged from the core's event, a moment after the status flips.
        let mut ended = Vec::new();
        for _ in 0..50 {
            ended = with_msg(&lines(&path), "capture ended").into_iter().cloned().collect();
            if !ended.is_empty() {
                break;
            }
            api::wait_for_capture(100).await.ok();
        }
        let all = lines(&path);
        let opened = with_msg(&all, "open_device");
        assert_eq!(opened.len(), 1);
        assert_eq!(opened[0]["source"], "ui");
        assert_eq!(opened[0]["module"], "ops");
        assert_eq!(opened[0]["ok"], true);
        assert_eq!(opened[0]["device"], Value::String(demo.id.clone()));
        let started = with_msg(&all, "capture started");
        assert_eq!(started.len(), 1, "{all:#?}");
        assert_eq!(ended.len(), 1, "{all:#?}");
        assert_eq!(started[0]["capture_index"], 1);
        assert_eq!(ended[0]["capture_index"], 1);
        assert_eq!(started[0]["session"], ended[0]["session"]);
        assert!(started[0]["session"].is_i64(), "{:?}", started[0]);
        assert_eq!(ended[0]["reason"], "completed");
        // In time order: the start is logged before the core is asked.
        let at = |msg: &str| all.iter().position(|l| l["msg"] == msg).unwrap();
        assert!(at("capture started") < at("capture ended"));
        assert!(at("capture started") < at("start_capture"));
        // A second capture counts on.
        api::start_capture(false).await.unwrap();
        api::wait_for_capture(TIMEOUT).await.unwrap();
        assert_eq!(with_msg(&lines(&path), "capture started")[1]["capture_index"], 2);
        // A failed operation is a warning with its error code.
        assert!(api::open_device("no-such-device".into()).await.is_err());
        let all = lines(&path);
        let failed = with_msg(&all, "open_device");
        let bad = failed.last().unwrap();
        assert_eq!(bad["ok"], false);
        assert_eq!(bad["level"], "warning");
        assert!(bad["error"].is_string());
        // Every line has the fixed fields.
        for l in &all {
            for key in ["ts", "level", "source", "module", "session", "msg"] {
                assert!(l.get(key).is_some(), "{key} missing in {l}");
            }
        }

        // ---- the level: 0 logs nothing, not even operations ----
        api::set_log_options(settings(0, true)).await.unwrap();
        let before = lines(&path).len();
        api::set_sample_limit(status.samples as u64).await.ok();
        assert_eq!(lines(&path).len(), before);
        api::set_log_options(settings(3, true)).await.unwrap();

        // ---- saving off: the file keeps its lines, the memory buffer goes on ----
        api::set_log_options(settings(3, false)).await.unwrap();
        assert!(!api::log_options().await.unwrap().save_to_file);
        let before_off = lines(&path).len();
        api::set_sample_limit(status.samples as u64).await.ok();
        assert_eq!(lines(&path).len(), before_off);
        assert!(log::recent().iter().any(|r| r.msg == "set_sample_limit" && r.level <= Level::Info));
        // On again: the core's "Set log level" line is the first one back.
        api::set_log_options(settings(3, true)).await.unwrap();
        let kept = lines(&path).len();
        assert_eq!(kept, before_off + 1);
        api::set_sample_limit(status.samples as u64).await.ok();
        assert_eq!(lines(&path).len(), kept + 1);

        // ---- clear: the file starts over with its first line ----
        api::clear_log_file().await.unwrap();
        let all = lines(&path);
        assert_eq!(all.len(), 1, "{all:#?}");
        assert_eq!(all[0]["msg"], "PXStudio started");
        api::set_sample_limit(status.samples as u64).await.ok();
        assert_eq!(lines(&path).len(), 2);
        assert!(api::log_options().await.unwrap().file_size > 0.0);
    });
    let _ = std::fs::remove_dir_all(&dir);
}
