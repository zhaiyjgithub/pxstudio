//! The demo device loads the decoders of its pattern file
//! (`demo/logic/protocol.demo`) at PXTOOL's moments: the core start, opening
//! the demo, a new demo tab, a switch back to logic and a pattern change.
//! One test, because the core is one per process.

use std::collections::BTreeMap;

use futures_executor::block_on;
use pxstudio_core::{
    api,
    model::{AnnotationQuery, DecoderState, WorkMode},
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

        // ---- a pattern change swaps them; the same pattern keeps them ----
        api::set_demo_pattern("random".into()).await.expect("random");
        assert!(demo_decoders().await.is_empty());
        api::set_demo_pattern("protocol".into()).await.expect("protocol");
        let loaded = demo_decoders().await;
        assert_eq!(ids(&loaded), IDS);
        api::set_demo_pattern("protocol".into()).await.expect("protocol again");
        let kept = demo_decoders().await;
        let instances = |s: &[DecoderState]| s.iter().map(|d| d.instance_id.clone()).collect::<Vec<_>>();
        assert_eq!(instances(&kept), instances(&loaded), "the same pattern keeps its decoders");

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
