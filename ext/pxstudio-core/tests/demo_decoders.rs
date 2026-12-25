//! The demo device loads the decoders of its pattern file
//! (`demo/logic/protocol.demo`) at PXTOOL's moments: the core start, opening
//! the demo, a new demo tab, a switch back to logic, a pattern change and a
//! collect mode change (Single the protocol pattern, Repeat and Loop random).
//! One test, because the core is one per process.

use std::collections::BTreeMap;

use futures_executor::block_on;
use pxstudio_core::{
    api,
    error::PxErrorCode,
    model::{AnnotationQuery, CollectMode, DecoderState, WorkMode},
    render,
};

const TIMEOUT: u64 = 60_000;
const IDS: [&str; 4] = ["i2c_c", "uart_c", "spi_c", "can_fd_c"];

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pxstudio-core-demo-decoders-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn ids(states: &[DecoderState]) -> Vec<&str> {
    states.iter().map(|d| d.decoder_id.as_str()).collect()
}

fn channels(pairs: &[(&str, i32)]) -> BTreeMap<String, i32> {
    pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

fn number(d: &DecoderState, option: &str) -> Option<f64> {
    d.options.get(option).and_then(|v| v.as_f64())
}

/// A word of exactly two hex digits, optionally with a `0x` prefix.
fn has_hex_byte(text: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric()).any(|word| {
        let digits = word.strip_prefix("0x").unwrap_or(word);
        digits.len() == 2 && digits.chars().all(|c| c.is_ascii_hexdigit())
    })
}

/// Retries a query while the core thread is busy.
fn query<T>(mut f: impl FnMut() -> Result<T, render::Busy>) -> T {
    for _ in 0..2000 {
        if let Ok(v) = f() {
            return v;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("the core stayed busy");
}
/// Runs `f` on another thread (the render thread's stand-in).
fn off_core<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::spawn(f).join().unwrap()
}
/// Decode spans of lane `lane` over the whole capture, off the core thread.
fn spans(instance_id: &str, lane: i32) -> Option<Vec<render::AnnSpan>> {
    let id = instance_id.to_string();
    off_core(move || query(|| render::decode_spans(&id, lane, 0.0, 1.0e6, 1000, 1000))).map(|s| s.spans)
}
/// The index of `d`'s lane whose title ends with `suffix`.
fn lane(d: &DecoderState, suffix: &str) -> i32 {
    d.lanes
        .iter()
        .find(|l| l.title.ends_with(suffix))
        .unwrap_or_else(|| panic!("no lane ending in {suffix}: {:?}", d.lanes))
        .index
}
async fn demo_decoders() -> Vec<DecoderState> {
    api::decoders().await.expect("decoders")
}

#[test]
fn demo_loads_its_pattern_decoders() {
    block_on(async {
        let device = api::current_device().await.unwrap().expect("a device at start");
        assert!(device.is_demo, "{device:?}");

        // ---- the core start loads the protocol pattern's decoders ----
        let states = demo_decoders().await;
        assert_eq!(ids(&states), IDS, "{states:#?}");
        let names: Vec<&str> = states.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["1:I²C", "1:UART", "1:SPI", "CAN-FD"]);
        let (i2c, uart, spi, can) = (&states[0], &states[1], &states[2], &states[3]);
        assert_eq!(i2c.stack.len(), 1, "{i2c:?}");
        assert_eq!(i2c.stack[0].decoder_id, "eeprom24xx_c");
        assert_eq!(i2c.stack[0].options.get("chip").and_then(|v| v.as_str()), Some("generic"));
        assert_eq!(i2c.stack[0].options.get("addr_counter").and_then(|v| v.as_f64()), Some(0.0));
        assert_eq!(i2c.channels, channels(&[("sda", 0), ("scl", 1)]));
        assert_eq!(uart.channels, channels(&[("rx", 5)]));
        assert_eq!(spi.channels, channels(&[("clk", 12), ("cs", 13), ("miso", 15), ("mosi", 14)]));
        assert_eq!(can.channels, channels(&[("can_rx", 9)]));
        assert_eq!(i2c.options.get("address_format").and_then(|v| v.as_str()), Some("shifted"));
        assert_eq!(number(uart, "baudrate"), Some(115200.0));
        assert_eq!(number(can, "nominal_bitrate"), Some(500000.0));
        assert_eq!(number(can, "sample_point"), Some(70.0));
        assert!(states.iter().all(|d| !d.missing_channels), "{states:#?}");
        // ---- the file's row show flags reach the waveform lanes ----
        let hidden = [
            ("i2c_c", "Bits/bytes"),
            ("i2c_c", "Fields"),
            ("spi_c", "MISO bits"),
            ("spi_c", "MOSI bits"),
        ];
        for d in &states {
            assert!(d.shown && d.stack.iter().all(|s| s.shown), "{d:?}");
            assert!(!d.lanes.is_empty(), "{d:?}");
            for l in &d.lanes {
                let off = hidden.iter().any(|(id, t)| *id == d.decoder_id && l.title.ends_with(t));
                assert_eq!(l.shown, !off, "{}: {l:?}", d.decoder_id);
            }
        }
        assert!(i2c.lanes.iter().any(|l| l.layer == 0) && i2c.lanes.iter().any(|l| l.layer == 1), "{:?}", i2c.lanes);
        assert!(i2c.lanes.iter().filter(|l| !l.shown).all(|l| l.layer == 1), "{:?}", i2c.lanes);

        // ---- a capture decodes every one of them ----
        api::start_capture(false).await.expect("start");
        let status = api::wait_for_capture(TIMEOUT).await.expect("capture ends");
        assert!(status.have_data, "{status:?}");
        let states = api::wait_for_decoders(TIMEOUT).await.expect("decoders finish");
        assert_eq!(ids(&states), IDS);
        for d in &states {
            assert!(d.error.is_none(), "{d:?}");
            assert!(d.rows.iter().any(|r| r.count > 0.0), "{} decodes nothing: {d:?}", d.decoder_id);
        }
        assert_eq!(states[0].stack.len(), 1, "the eeprom layer stays: {:?}", states[0]);
        let page = api::annotations(AnnotationQuery {
            instance_id: states[0].instance_id.clone(),
            limit: Some(10_000),
            ..Default::default()
        })
        .await
        .expect("I²C annotations");
        assert!(
            page.items.iter().any(|a| a.texts.iter().any(|t| has_hex_byte(t))),
            "no I²C annotation shows a hex byte: {:?}",
            page.items.iter().take(20).collect::<Vec<_>>()
        );

        // ---- the waveform draws shown lanes only ----
        let i2c = &states[0];
        let id = i2c.instance_id.clone();
        let drawn = i2c
            .lanes
            .iter()
            .find(|l| l.layer == 0 && l.shown && l.count > 0.0)
            .unwrap_or_else(|| panic!("no shown I²C lane with annotations: {:?}", i2c.lanes))
            .index;
        assert!(spans(&id, drawn).is_some_and(|s| !s.is_empty()), "lane {drawn} draws nothing");
        let fields = lane(i2c, "Fields");
        assert!(spans(&id, fields).is_none(), "the hidden Fields lane draws");
        assert!(spans(&id, i2c.lanes.len() as i32).is_none());
        // ---- lanes and layers show and hide ----
        api::set_decoder_lane_shown(id.clone(), drawn, false).await.expect("hide a lane");
        assert!(!demo_decoders().await[0].lanes[drawn as usize].shown);
        assert!(spans(&id, drawn).is_none());
        api::set_decoder_lane_shown(id.clone(), drawn, true).await.expect("show the lane");
        assert!(demo_decoders().await[0].lanes[drawn as usize].shown);
        assert!(spans(&id, drawn).is_some());
        assert_eq!(
            api::set_decoder_lane_shown(id.clone(), 999, true).await.unwrap_err().code,
            PxErrorCode::InvalidRequest
        );
        let ops = lane(i2c, "Operations");
        assert!(spans(&id, ops).is_some(), "the eeprom's Operations lane is drawn");
        api::set_decoder_layer_shown(id.clone(), 1, false).await.expect("hide the eeprom layer");
        let now = demo_decoders().await;
        assert!(now[0].shown && !now[0].stack[0].shown, "{:?}", now[0]);
        assert!(spans(&id, ops).is_none(), "a hidden layer draws nothing");
        api::set_decoder_layer_shown(id.clone(), 1, true).await.expect("show the eeprom layer");
        assert!(demo_decoders().await[0].stack[0].shown);
        assert!(spans(&id, ops).is_some());
        api::set_decoder_layer_shown(id.clone(), 0, false).await.expect("hide the I²C layer");
        assert!(!demo_decoders().await[0].shown);
        assert!(spans(&id, drawn).is_none());
        api::set_decoder_layer_shown(id.clone(), 0, true).await.expect("show the I²C layer");
        assert_eq!(
            api::set_decoder_layer_shown(id.clone(), 2, true).await.unwrap_err().code,
            PxErrorCode::InvalidRequest
        );
        // ---- a stacked layer's options ----
        let counter = |v: serde_json::Value| BTreeMap::from([("addr_counter".to_string(), v)]);
        api::update_stacked_decoder(id.clone(), 0, counter(16.into())).await.expect("addr_counter 16");
        let after = api::wait_for_decoders(TIMEOUT).await.expect("decoders finish");
        assert_eq!(after[0].stack[0].options.get("addr_counter").and_then(|v| v.as_f64()), Some(16.0), "{:?}", after[0]);
        assert_eq!(after[0].stack[0].options.get("chip").and_then(|v| v.as_str()), Some("generic"));
        assert!(after[0].error.is_none(), "{:?}", after[0]);
        assert_eq!(
            api::update_stacked_decoder(id.clone(), 5, counter(1.into())).await.unwrap_err().code,
            PxErrorCode::InvalidRequest
        );
        assert_eq!(
            api::update_stacked_decoder(id.clone(), 0, counter("x".into())).await.unwrap_err().code,
            PxErrorCode::InvalidRequest
        );
        assert_eq!(
            api::update_stacked_decoder(id.clone(), 0, BTreeMap::from([("nope".to_string(), 1.into())]))
                .await
                .unwrap_err()
                .code,
            PxErrorCode::InvalidRequest
        );
        api::update_stacked_decoder(id.clone(), 0, counter(0.into())).await.expect("addr_counter back to 0");
        api::wait_for_decoders(TIMEOUT).await.expect("decoders finish");
        // ---- a pattern change swaps them; the same pattern keeps them ----
        api::set_demo_pattern("random".into()).await.expect("random");
        assert!(demo_decoders().await.is_empty());
        api::set_demo_pattern("protocol".into()).await.expect("protocol");
        let loaded = demo_decoders().await;
        assert_eq!(ids(&loaded), IDS);
        api::start_capture(false).await.expect("start again");
        let captured = api::wait_for_capture(TIMEOUT).await.expect("capture ends again");
        assert!(captured.samples > 0.0 && captured.captures >= 2.0, "{captured:?}");
        api::wait_for_decoders(TIMEOUT).await.expect("decoders finish again");
        api::set_demo_pattern("protocol".into()).await.expect("protocol again");
        let after = api::capture_status().await.unwrap();
        assert_eq!(after.samples, captured.samples, "the same pattern keeps the data");
        assert_eq!(after.captures, captured.captures);
        let kept = demo_decoders().await;
        let instances = |s: &[DecoderState]| s.iter().map(|d| d.instance_id.clone()).collect::<Vec<_>>();
        assert_eq!(instances(&kept), instances(&loaded), "the same pattern keeps its decoders");

        // ---- the collect mode sets the pattern (PXTOOL's SamplingBar::on_mode_changed) ----
        let mode = || async {
            let cfg = api::sample_config().await.unwrap();
            (cfg.collect_mode, cfg.pattern.unwrap_or_default())
        };
        api::set_collect_mode(CollectMode::Repeat).await.expect("repeat");
        assert_eq!(mode().await, (CollectMode::Repeat, "random".to_string()));
        assert!(demo_decoders().await.is_empty(), "random has no decoders");
        assert_eq!(api::traces().await.unwrap().len(), 16, "the channels are rebuilt");
        api::set_collect_mode(CollectMode::Loop).await.expect("loop");
        assert_eq!(mode().await, (CollectMode::Loop, "random".to_string()));
        assert!(demo_decoders().await.is_empty());
        api::set_collect_mode(CollectMode::Single).await.expect("single");
        assert_eq!(mode().await, (CollectMode::Single, "protocol".to_string()));
        let single = demo_decoders().await;
        assert_eq!(ids(&single), IDS, "Single brings the protocol pattern's decoders");
        // The same mode again is no change: the decoders stay.
        api::set_collect_mode(CollectMode::Single).await.expect("single again");
        assert_eq!(instances(&demo_decoders().await), instances(&single));
        // ---- a pattern chosen afterwards (PXTOOL's DSV_MSG_END_DEVICE_OPTIONS) ----
        // A protocol pattern collects once; random keeps the collect mode.
        api::set_collect_mode(CollectMode::Repeat).await.expect("repeat");
        api::set_demo_pattern("protocol".into()).await.expect("protocol in repeat");
        assert_eq!(mode().await, (CollectMode::Single, "protocol".to_string()));
        assert_eq!(ids(&demo_decoders().await), IDS);
        api::set_demo_pattern("random".into()).await.expect("random in single");
        assert_eq!(mode().await, (CollectMode::Single, "random".to_string()));
        assert!(demo_decoders().await.is_empty());
        api::set_demo_pattern("protocol".into()).await.expect("protocol");
        assert_eq!(mode().await, (CollectMode::Single, "protocol".to_string()));
        assert_eq!(ids(&demo_decoders().await), IDS);

        // ---- the oscilloscope has none; back in logic they load ----
        api::set_work_mode(WorkMode::Dso).await.expect("dso");
        assert!(demo_decoders().await.is_empty());
        api::set_work_mode(WorkMode::Logic).await.expect("logic");
        assert_eq!(ids(&demo_decoders().await), IDS);

        // ---- opening the demo loads them ----
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("the demo device");
        api::open_device(demo.id.clone()).await.expect("open the demo");
        assert_eq!(ids(&demo_decoders().await), IDS);

        // ---- the view order is in the core: a stored configuration has it ----
        let file = scratch("demo.dsc");
        api::store_config(file.to_string_lossy().into_owned()).await.expect("store");
        let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(json["channel"][0]["view_index"], 1, "{}", json["channel"][0]);
        let decoders = json["decoder"].as_array().expect("decoders in the configuration");
        let i2c = decoders
            .iter()
            .find(|d| d["id"] == "i2c_c" || d["id"] == "1:i2c" || d["label"] == "1:I²C")
            .unwrap_or_else(|| panic!("no I²C entry: {decoders:?}"));
        assert_eq!(i2c["view_index"], 0, "{i2c}");

        // ---- a new demo tab loads them ----
        let (tab, _) = api::create_session(String::new()).await.expect("a demo tab");
        let list = api::sessions().await.unwrap();
        assert!(list.iter().any(|s| s.id == tab && s.active), "{list:?}");
        assert_eq!(ids(&demo_decoders().await), IDS);
    });
}
