//! The whole chain on the demo device, no hardware: open → capture → read
//! the snapshot → add a decoder → page annotations → measure → save →
//! export → reopen the saved file. One test, because the core is one per
//! process (QCoreApplication, libsigrok and the session are singletons).

use std::collections::BTreeMap;

use futures_executor::block_on;
use pxstudio_core::{
    api,
    core::EventKind,
    error::PxErrorCode,
    model::{AnnotationQuery, CaptureState, CollectMode, DecoderSpec, ExportOptions, TracePatch},
};

const TIMEOUT: u64 = 60_000;

/// Removes the decoders the demo's pattern file loads, so the test sees only its own.
async fn clear_decoders() {
    for d in api::decoders().await.unwrap() {
        api::remove_decoder(d.instance_id).await.unwrap();
    }
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pxstudio-core-chain-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

#[test]
fn demo_capture_decode_save_export_reopen() {
    block_on(async {
        // ---- open ----
        let devices = api::devices().await.expect("devices");
        let demo = devices
            .iter()
            .find(|d| d.name == "Demo Device")
            .unwrap_or_else(|| panic!("no demo device in {devices:?}"));
        api::open_device(demo.id.clone()).await.expect("open the demo");
        clear_decoders().await;
        let device = api::current_device().await.unwrap().expect("a device");
        assert!(device.is_demo);

        let bad = api::open_device("nope".into()).await.unwrap_err();
        assert_eq!(bad.code, PxErrorCode::InvalidRequest);

        // The protocol pattern replays recorded I²C/UART/SPI traffic.
        let config = api::sample_config().await.unwrap();
        assert!(config.patterns.iter().any(|p| p == "protocol"), "{config:?}");
        api::set_demo_pattern("protocol".into()).await.expect("pattern");
        let config = api::sample_config().await.unwrap();
        assert_eq!(config.pattern.as_deref(), Some("protocol"));
        assert!(!config.sample_rates.is_empty());
        // Collect mode round-trips through the session.
        assert_eq!(config.collect_mode, CollectMode::Single);
        api::set_collect_mode(CollectMode::Repeat).await.expect("collect mode");
        assert_eq!(api::sample_config().await.unwrap().collect_mode, CollectMode::Repeat);
        api::set_collect_mode(CollectMode::Single).await.expect("collect mode");
        // On the demo Single brings the protocol pattern's decoders back (PXTOOL); this test adds its own.
        clear_decoders().await;

        // The device's own sample depths: ascending, aligned, within the hardware.
        let depths = config.sample_depths.clone();
        assert!(depths.len() >= 2, "{config:?}");
        // The demo's protocol pattern reports no hardware depth (0), so the
        // list tops out at the current limit, as PXTOOL does.
        let top = if config.hardware_depth > 0.0 { config.hardware_depth } else { config.sample_limit };
        assert!(depths.windows(2).all(|w| w[0] < w[1]), "{depths:?}");
        for d in &depths {
            assert!(*d >= 1024.0 && *d <= top, "{d} in {depths:?}");
            assert!(d % 1024.0 == 0.0 || *d == top, "{d} is not aligned");
        }
        let original_limit = config.sample_limit;
        for d in &depths[..2] {
            api::set_sample_limit(*d as u64).await.expect("sample limit");
            assert_eq!(api::sample_config().await.unwrap().sample_limit, *d);
        }
        api::set_sample_limit(original_limit as u64).await.expect("restore the limit");

        let traces = api::traces().await.unwrap();
        assert_eq!(traces.len(), 16, "{traces:?}");
        assert_eq!(traces[5].name, "UART");

        // ---- capture ----
        let mut events = pxstudio_core::core::subscribe();
        api::start_capture(false).await.expect("start");
        assert_eq!(
            api::start_capture(false).await.unwrap_err().code,
            PxErrorCode::CaptureInProgress
        );
        let status = api::wait_for_capture(TIMEOUT).await.expect("capture ends");
        assert_eq!(status.state, CaptureState::Stopped, "{status:?}");
        assert!(status.have_data);
        assert!(status.samples > 0.0);
        assert_eq!(status.sample_rate, config.sample_rate);
        let mut kinds = Vec::new();
        while let Ok(e) = events.try_recv() {
            kinds.push(e.kind);
        }
        assert!(kinds.contains(&EventKind::CoreMessage), "{kinds:?}");
        println!(
            "captured {} samples at {} Hz; {} events",
            status.samples,
            status.sample_rate,
            kinds.len()
        );

        // ---- view state ----
        let view = api::set_view_width(800).await.unwrap();
        assert_eq!(view.width, 800.0);
        let fit = api::zoom_fit().await.unwrap();
        assert!(fit.samples_per_pixel > 0.0);
        let zoomed = api::zoom(1.0, None).await.unwrap();
        assert!(zoomed.samples_per_pixel < fit.samples_per_pixel);
        let region = api::show_region(1000, 2000).await.unwrap();
        assert!(region.offset_samples <= 1000.5);
        let key = api::add_cursor(1000).await.unwrap();
        let view = api::view_state().await.unwrap();
        assert_eq!(view.cursors.len(), 1);
        assert_eq!(view.cursors[0].key, key as f64);
        assert_eq!(view.cursors[0].sample, 1000.0);
        let moved = api::move_cursor(key, 1500).await.unwrap();
        assert_eq!(moved.cursors[0].sample, 1500.0);
        assert_eq!(api::remove_cursor(key + 99).await.unwrap_err().code, PxErrorCode::InvalidRequest);
        assert!(api::remove_cursor(key).await.unwrap().cursors.is_empty());

        // ---- trace patch ----
        api::set_trace(5, TracePatch { name: Some("RX".into()), color: Some("#ff8000".into()), enabled: None })
            .await
            .expect("patch");
        let traces = api::traces().await.unwrap();
        assert_eq!(traces[5].name, "RX");
        assert_eq!(traces[5].color, "#ff8000ff");
        assert_eq!(
            api::set_trace(5, TracePatch { color: Some("orange".into()), ..Default::default() })
                .await
                .unwrap_err()
                .code,
            PxErrorCode::InvalidRequest
        );

        // ---- decoder ----
        let decoders = api::available_decoders().await.unwrap();
        let uart = decoders.iter().find(|d| d.id == "uart_c").expect("uart_c");
        assert!(uart.channels.iter().any(|c| c.id == "rx"));
        assert!(uart.options.iter().any(|o| o.id == "baudrate"));

        let missing = api::add_decoder(DecoderSpec { id: "nosuch_c".into(), ..Default::default() }).await;
        assert_eq!(missing.unwrap_err().code, PxErrorCode::DecoderNotFound);

        let id = api::add_decoder(DecoderSpec {
            id: "uart_c".into(),
            channels: BTreeMap::from([("rx".into(), 5)]),
            options: Some(BTreeMap::from([("baudrate".into(), 115200.into())])),
            label: Some("UART".into()),
            stack_on: None,
        })
        .await
        .expect("add uart_c");
        let states = api::wait_for_decoders(TIMEOUT).await.expect("decoding ends");
        let state = states.iter().find(|d| d.instance_id == id).expect("the decoder");
        assert!(state.error.is_none(), "{state:?}");
        let total: f64 = state.rows.iter().map(|r| r.count).sum();
        assert!(total > 0.0, "no annotations: {state:?}");

        // ---- the state reports what the decoder runs with ----
        assert_eq!(state.channels, BTreeMap::from([("rx".to_string(), 5)]), "{state:?}");
        assert_eq!(state.options["baudrate"].as_f64(), Some(115200.0), "{state:?}");
        assert!(state.options.contains_key("parity"), "{state:?}");
        // ---- update in place: same id, same place, new values ----
        let second = api::add_decoder(DecoderSpec {
            id: "uart_c".into(),
            channels: BTreeMap::from([("rx".into(), 6)]),
            label: Some("UART 2".into()),
            ..Default::default()
        })
        .await
        .expect("add a second uart_c");
        let states = api::wait_for_decoders(TIMEOUT).await.unwrap();
        assert_eq!(states.iter().map(|d| d.instance_id.as_str()).collect::<Vec<_>>(), [id.as_str(), second.as_str()]);
        api::update_decoder(
            id.clone(),
            DecoderSpec {
                id: "uart_c".into(),
                channels: BTreeMap::from([("rx".into(), 7)]),
                options: Some(BTreeMap::from([("baudrate".into(), 9600.into())])),
                label: None,
                stack_on: None,
            },
        )
        .await
        .expect("update uart_c");
        let states = api::wait_for_decoders(TIMEOUT).await.unwrap();
        assert_eq!(states.iter().map(|d| d.instance_id.as_str()).collect::<Vec<_>>(), [id.as_str(), second.as_str()]);
        assert_eq!(states[0].name, "UART");
        assert_eq!(states[0].channels, BTreeMap::from([("rx".to_string(), 7)]), "{:?}", states[0]);
        assert_eq!(states[0].options["baudrate"].as_f64(), Some(9600.0));
        assert_eq!(states[0].options["parity"], state.options["parity"], "options not named keep their value");
        assert!(states[0].error.is_none(), "{:?}", states[0]);
        assert_eq!(states[1].channels, BTreeMap::from([("rx".to_string(), 6)]));
        let bad = api::update_decoder("0".into(), DecoderSpec::default()).await;
        assert_eq!(bad.unwrap_err().code, PxErrorCode::DecoderNotFound);
        let bad = api::update_decoder(
            id.clone(),
            DecoderSpec { options: Some(BTreeMap::from([("baudrate".into(), "fast".into())])), ..Default::default() },
        )
        .await;
        assert_eq!(bad.unwrap_err().code, PxErrorCode::InvalidRequest);
        // Back to the first values; the second decoder goes.
        api::update_decoder(
            id.clone(),
            DecoderSpec {
                id: "uart_c".into(),
                channels: BTreeMap::from([("rx".into(), 5)]),
                options: Some(BTreeMap::from([("baudrate".into(), 115200.into())])),
                label: None,
                stack_on: None,
            },
        )
        .await
        .expect("restore uart_c");
        api::remove_decoder(second).await.unwrap();
        let states = api::wait_for_decoders(TIMEOUT).await.unwrap();
        assert_eq!(states.len(), 1);
        assert_eq!(states[0].instance_id, id);
        assert_eq!(states[0].channels, state.channels);
        let again: f64 = states[0].rows.iter().map(|r| r.count).sum();
        assert_eq!(again, total, "decoding again gives the same annotations");
        // Restored from a session file's JSON onto the current data: it decodes
        // and reports the saved values.
        let loaded = api::load_decoders(
            r#"[{"id":"uart","channel":[{"rx":5}],"options":{"baudrate":"115200","parity":"odd"}}]"#.into(),
        )
        .await
        .expect("load decoders");
        let restored = loaded[0].instance_id.clone().expect("restored");
        let states = api::wait_for_decoders(TIMEOUT).await.expect("the restored decoder decodes");
        let state2 = states.iter().find(|d| d.instance_id == restored).unwrap();
        assert_eq!(state2.channels, BTreeMap::from([("rx".to_string(), 5)]));
        assert_eq!(state2.options["baudrate"].as_f64(), Some(115200.0));
        assert_eq!(state2.options["parity"].as_str(), Some("odd"));
        assert!(state2.progress >= 1.0, "{state2:?}");
        api::remove_decoder(restored).await.unwrap();
        // Restored with a required channel missing, then given it: it decodes
        // in place.
        let loaded = api::load_decoders(r#"[{"id":"i2c","channel":[{"sda":0}],"options":{}}]"#.into())
            .await
            .expect("load i2c");
        assert!(loaded[0].missing_channels);
        let i2c = loaded[0].instance_id.clone().expect("restored");
        api::update_decoder(
            i2c.clone(),
            DecoderSpec { channels: BTreeMap::from([("sda".into(), 0), ("scl".into(), 1)]), ..Default::default() },
        )
        .await
        .expect("assign scl");
        let states = api::wait_for_decoders(TIMEOUT).await.expect("i2c decodes");
        let i2c_state = states.iter().find(|d| d.instance_id == i2c).unwrap();
        assert!(!i2c_state.missing_channels, "{i2c_state:?}");
        assert!(i2c_state.rows.iter().map(|r| r.count).sum::<f64>() > 0.0, "{i2c_state:?}");
        api::remove_decoder(i2c).await.unwrap();
        // ---- annotations, paged ----
        let all = api::annotations(AnnotationQuery { instance_id: id.clone(), limit: Some(10_000), ..Default::default() })
            .await
            .unwrap();
        assert_eq!(all.total, total);
        let page = api::annotations(AnnotationQuery {
            instance_id: id.clone(),
            offset: Some(2.0),
            limit: Some(3),
            ..Default::default()
        })
        .await
        .unwrap();
        assert_eq!(page.total, total);
        assert_eq!(page.items.len(), 3.min(total as usize - 2));
        assert_eq!(page.items[0], all.items[2]);
        let first = all.items[0].clone();
        let ranged = api::annotations(AnnotationQuery {
            instance_id: id.clone(),
            start: Some(first.start),
            end: Some(first.end),
            ..Default::default()
        })
        .await
        .unwrap();
        assert!(ranged.total >= 1.0 && ranged.total < total, "{} of {total}", ranged.total);
        assert!(ranged.items.contains(&first));
        println!("{total} annotations; first {:?}", first.texts);

        let bad = api::annotations(AnnotationQuery { instance_id: "0".into(), ..Default::default() }).await;
        assert_eq!(bad.unwrap_err().code, PxErrorCode::DecoderNotFound);
        let bad = api::annotations(AnnotationQuery { instance_id: id.clone(), start: Some(-5.0), ..Default::default() }).await;
        assert_eq!(bad.unwrap_err().code, PxErrorCode::InvalidRequest);

        // ---- measurements ----
        assert!(api::measurements().await.unwrap().is_empty());
        let mid = ((first.start + first.end) / 2.0) as u64;
        api::set_measure_point(5, mid).await.unwrap();
        let values = api::measurements().await.unwrap();
        assert_eq!(values.len(), 4, "{values:?}");
        assert!(values[0].valid && values[0].value > 0.0 && values[0].unit == "s", "{values:?}");
        // The hover measure reads the same pulse and keeps no measure point.
        let pulse = api::pulse_at(5, mid).await.unwrap();
        assert!(pulse.valid && pulse.start <= mid as f64 && pulse.mid > mid as f64, "{pulse:?}");
        assert_eq!(pulse.width, values[0].value);
        assert_eq!(pulse.period_valid, values[1].valid);
        api::clear_measure_point().await.unwrap();
        assert!(api::measurements().await.unwrap().is_empty());
        assert!(api::pulse_at(5, mid).await.unwrap().valid);
        assert!(!api::pulse_at(99, mid).await.unwrap().valid);
        assert!(!api::pulse_at(5, u64::MAX / 2).await.unwrap().valid);

        // ---- save, export ----
        let saved = scratch("capture.dsl");
        let mut last = 0.0;
        api::save(saved.to_string_lossy().into_owned(), |p| last = p).await.expect("save");
        assert_eq!(last, 1.0);
        assert!(std::fs::metadata(&saved).unwrap().len() > 0);

        let formats = api::export_formats().await.unwrap();
        assert!(formats.iter().any(|f| f.id == "csv"), "{formats:?}");
        let csv = scratch("capture.csv");
        api::export(ExportOptions { path: csv.to_string_lossy().into_owned(), format: Some("csv".into()), ..Default::default() }, |_| {})
            .await
            .expect("export");
        let text = std::fs::read_to_string(&csv).unwrap();
        assert!(text.lines().count() > 10, "{}", &text[..text.len().min(400)]);

        // ---- reopen ----
        let results = api::open_file(saved.to_string_lossy().into_owned()).await.expect("reopen");
        assert_eq!(results.len(), 1, "{results:?}");
        assert_eq!(results[0].resolved_id, "uart_c");
        let reopened = api::wait_for_capture(TIMEOUT).await.unwrap();
        assert!(reopened.have_data, "{reopened:?}");
        assert_eq!(reopened.samples, status.samples);
        assert!(api::current_device().await.unwrap().unwrap().is_file);
        let states = api::wait_for_decoders(TIMEOUT).await.unwrap();
        assert_eq!(states.len(), 1);
        let total_again: f64 = states[0].rows.iter().map(|r| r.count).sum();
        assert_eq!(total_again, total);
        // A decoder restored from the file reports its saved values.
        assert_eq!(states[0].channels, BTreeMap::from([("rx".to_string(), 5)]), "{:?}", states[0]);
        assert_eq!(states[0].options["baudrate"].as_f64(), Some(115200.0), "{:?}", states[0]);

        let missing = api::open_file("/no/such/file.dsl".into()).await.unwrap_err();
        assert_eq!(missing.code, PxErrorCode::LoadFailed);

        // Back from the file to the demo (libsigrok closed the file's
        // device twice and refused the switch).
        api::open_device(demo.id.clone()).await.expect("back to the demo");
        assert!(api::current_device().await.unwrap().unwrap().is_demo);
    });
}
