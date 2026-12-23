//! `.dsc` session configurations on the demo device: store, change, load and
//! see every section come back; bad, old and mismatching files give typed
//! errors; Default resets. One test, because the core is one per process.
use std::collections::BTreeMap;

use futures_executor::block_on;
use pxstudio_core::{
    api,
    error::PxErrorCode,
    model::{DecoderSpec, DeviceOptionValue, LogicTrigger, TracePatch, TriggerMode},
};

const TIMEOUT: u64 = 60_000;

/// Removes the decoders the demo's pattern file loads, so the test sees only its own.
async fn clear_decoders() {
    for d in api::decoders().await.unwrap() {
        api::remove_decoder(d.instance_id).await.unwrap();
    }
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pxstudio-core-config-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn path(p: &std::path::Path) -> String {
    p.to_str().unwrap().to_string()
}

async fn trace(index: i32) -> pxstudio_core::model::TraceInfo {
    api::traces().await.unwrap().into_iter().find(|t| t.index == index).unwrap_or_else(|| panic!("trace {index}"))
}

fn pattern(symbols: &[(usize, char)], channels: usize) -> String {
    let mut p = vec!['X'; channels];
    for (channel, symbol) in symbols {
        p[*channel] = *symbol;
    }
    p.into_iter().collect()
}

fn uart(rx: i32) -> DecoderSpec {
    DecoderSpec {
        id: "uart_c".into(),
        channels: BTreeMap::from([("rx".into(), rx)]),
        options: Some(BTreeMap::from([("baudrate".into(), 9600.into())])),
        label: None,
        stack_on: None,
    }
}

#[test]
fn demo_session_config_round_trip() {
    block_on(async {
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo device");
        api::open_device(demo.id.clone()).await.expect("open the demo");
        clear_decoders().await;

        // ---- a configuration to store ----
        let sampling = api::sample_config().await.unwrap();
        assert!(sampling.sample_depths.len() >= 2, "{sampling:?}");
        let limit_a = sampling.sample_depths[0] as u64;
        let limit_b = sampling.sample_depths[1] as u64;
        api::set_sample_limit(limit_a).await.expect("limit");
        let heights = api::device_options().await.unwrap().into_iter().find(|o| o.id == "max_height").unwrap();
        let height_a = heights.choice_value.clone().unwrap();
        let height_b = heights.choices.iter().find(|c| c.id != height_a).unwrap().id.clone();

        let state = api::trigger_state().await.unwrap();
        let n = state.capabilities.channels as usize;
        let trigger = LogicTrigger {
            enabled: true,
            position: 30,
            mode: TriggerMode::Simple,
            simple: pattern(&[(0, 'R'), (3, '1')], n),
            stages: state.logic.stages.clone(),
            serial: state.logic.serial.clone(),
        };
        api::set_logic_trigger(trigger.clone()).await.expect("trigger");
        // A channel switched on or off rebuilds the traces, so that goes first.
        api::set_trace(7, TracePatch { enabled: Some(false), ..Default::default() }).await.expect("disable");
        api::set_trace(3, TracePatch { name: Some("clock".into()), color: Some("#112233".into()), ..Default::default() })
            .await
            .expect("rename");
        // Decoders need data.
        api::start_capture(true).await.expect("capture");
        api::wait_for_capture(TIMEOUT).await.expect("capture ends");
        let id = api::add_decoder(uart(5)).await.expect("decoder");
        api::wait_for_decoders(TIMEOUT).await.unwrap();

        let file = scratch("session.dsc");
        api::store_config(path(&file)).await.expect("store");
        let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(json["Version"], 3);
        assert_eq!(json["DeviceMode"], 0);
        assert!(json["Device"].as_str().is_some_and(|d| !d.is_empty()), "{json}");
        assert!(json["channel"].as_array().is_some_and(|c| c.len() >= 8), "{json}");
        assert!(json["pxstudioTrigger"]["logic"].is_object(), "{json}");
        assert_eq!(json["decoder"][0]["id"], "uart_c");
        let _ = id;

        // ---- change everything ----
        api::set_sample_limit(limit_b).await.unwrap();
        api::set_device_option("max_height".into(), DeviceOptionValue { choice_value: Some(height_b.clone()), ..Default::default() })
            .await
            .unwrap();
        api::set_logic_trigger(LogicTrigger { enabled: false, position: 60, simple: pattern(&[], n), ..trigger.clone() })
            .await
            .unwrap();
        api::set_trace(7, TracePatch { enabled: Some(true), ..Default::default() }).await.unwrap();
        api::set_trace(3, TracePatch { name: Some("other".into()), color: Some("#445566".into()), ..Default::default() })
            .await
            .unwrap();
        for d in api::decoders().await.unwrap() {
            api::remove_decoder(d.instance_id).await.unwrap();
        }
        assert!(api::decoders().await.unwrap().is_empty());

        // ---- load: every section is back ----
        let result = api::load_config(path(&file)).await.expect("load");
        println!("{result:?}");
        for section in ["deviceOptions", "channels", "trigger", "decoders"] {
            assert!(result.applied.iter().any(|a| a == section), "{section} in {result:?}");
        }
        assert!(result.skipped.is_empty(), "{result:?}");
        assert_eq!(result.decoders.len(), 1);
        assert!(result.decoders[0].instance_id.is_some(), "{result:?}");
        assert_eq!(api::sample_config().await.unwrap().sample_limit as u64, limit_a);
        let height = api::device_options().await.unwrap().into_iter().find(|o| o.id == "max_height").unwrap();
        assert_eq!(height.choice_value, Some(height_a.clone()));
        assert_eq!(api::trigger_state().await.unwrap().logic, trigger);
        let clock = trace(3).await;
        assert_eq!((clock.name.as_str(), clock.color.as_str(), clock.enabled), ("clock", "#112233ff", true));
        assert!(!trace(7).await.enabled);
        // Switching channels drops the captured data; the decoder decodes the next capture.
        api::start_capture(true).await.expect("capture");
        api::wait_for_capture(TIMEOUT).await.expect("capture ends");
        let states = api::wait_for_decoders(TIMEOUT).await.unwrap();
        assert_eq!(states.len(), 1);
        assert_eq!(states[0].channels, BTreeMap::from([("rx".to_string(), 5)]));
        assert_eq!(states[0].options["baudrate"].as_f64(), Some(9600.0));

        // ---- typed errors, nothing changes ----
        let code = |r: Result<_, pxstudio_core::error::PxError>| r.map(|_: pxstudio_core::model::ConfigLoadResult| ()).unwrap_err().code;
        assert_eq!(code(api::load_config(path(&scratch("missing.dsc"))).await), PxErrorCode::LoadFailed);
        assert_eq!(code(api::load_config(String::new()).await), PxErrorCode::InvalidRequest);
        let write = |name: &str, text: String| {
            let p = scratch(name);
            std::fs::write(&p, text).unwrap();
            path(&p)
        };
        assert_eq!(code(api::load_config(write("bad.dsc", "{ not json".into())).await), PxErrorCode::InvalidRequest);
        assert_eq!(code(api::load_config(write("array.dsc", "[]".into())).await), PxErrorCode::InvalidRequest);
        assert_eq!(code(api::load_config(write("noversion.dsc", "{}".into())).await), PxErrorCode::InvalidRequest);
        let with = |version: i64, mode: i64, device: &serde_json::Value| {
            serde_json::json!({"Version": version, "Device": device, "DeviceMode": mode, "channel": []}).to_string()
        };
        let driver = &json["Device"];
        assert_eq!(code(api::load_config(write("old.dsc", with(1, 0, driver))).await), PxErrorCode::InvalidRequest);
        assert_eq!(code(api::load_config(write("mode.dsc", with(3, 1, driver))).await), PxErrorCode::InvalidState);
        assert_eq!(code(api::load_config(write("device.dsc", with(3, 0, &"other".into()))).await), PxErrorCode::InvalidState);
        assert_eq!(trace(3).await.name, "clock", "a refused file changed the session");
        assert_eq!(api::decoders().await.unwrap().len(), 1, "a refused file removed a decoder");

        // A channel the device does not have is skipped and reported.
        let extra = serde_json::json!({
            "Version": 3, "Device": driver, "DeviceMode": 0,
            "channel": [{"index": 99, "type": 0, "enabled": true, "name": "x"},
                        {"index": 0, "type": 0, "enabled": true, "name": "zero"}],
        });
        let result = api::load_config(write("extra.dsc", extra.to_string())).await.expect("a file with an unknown channel");
        assert!(result.skipped.iter().any(|s| s.section == "channels" && s.reason.contains("99")), "{result:?}");
        assert_eq!(trace(0).await.name, "zero");
        assert!(!trace(3).await.enabled, "channels the file does not list go off, as in PXTOOL");
        assert!(api::decoders().await.unwrap().is_empty(), "loading removes the session's decoders first");

        // ---- not while capturing ----
        api::load_config(path(&file)).await.expect("reload");
        api::start_capture(true).await.expect("start");
        match api::load_config(path(&file)).await {
            Err(error) => assert_eq!(error.code, PxErrorCode::CaptureInProgress, "{error:?}"),
            Ok(_) => assert!(!api::capture_status().await.unwrap().state.is_running()),
        }
        api::wait_for_capture(TIMEOUT).await.expect("capture ends");

        // ---- default resets ----
        let result = api::default_config().await.expect("default");
        println!("{result:?}");
        assert!(result.skipped.is_empty(), "{result:?}");
        assert!(api::decoders().await.unwrap().is_empty());
        let t3 = trace(3).await;
        assert_eq!((t3.name.as_str(), t3.enabled), ("3", true));
        assert!(trace(7).await.enabled);
        let reset = api::trigger_state().await.unwrap().logic;
        assert!(!reset.enabled && reset.mode == TriggerMode::Simple, "{reset:?}");
        assert_eq!(reset, state.logic);
    });
}
