//! The channel list follows the device, and a channel's name is the typed
//! one, else `<protocol> <channel>` of the decoder that reads it, else the
//! driver's. One test, because the core is one per process.
use std::collections::BTreeMap;
use futures_executor::block_on;
use pxstudio_core::{
    api,
    model::{DecoderSpec, DeviceOptionValue, TraceInfo, TracePatch},
};
async fn traces() -> Vec<TraceInfo> {
    api::traces().await.unwrap()
}
async fn trace(index: i32) -> TraceInfo {
    traces().await.into_iter().find(|t| t.index == index).unwrap_or_else(|| panic!("trace {index}"))
}
fn rename(name: &str) -> TracePatch {
    TracePatch { name: Some(name.into()), ..Default::default() }
}
fn i2c() -> DecoderSpec {
    DecoderSpec {
        id: "i2c_c".into(),
        channels: BTreeMap::from([("sda".to_string(), 3), ("scl".to_string(), 4)]),
        options: None,
        label: None,
        stack_on: None,
    }
}
#[test]
fn channel_names() {
    block_on(async {
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("the demo device");
        let upstream = devices.iter().find(|d| d.name == "Upstream Compat Demo").expect("the upstream demo");
        // ---- the list follows the device ----
        let at_start = traces().await;
        assert_eq!(at_start.len(), 16);
        // The demo's I²C decoder reads channels 0 and 1; the driver names them SDA and SCL.
        assert_eq!((at_start[0].name.as_str(), at_start[0].base_name.as_str(), at_start[0].custom), ("I²C SDA", "SDA", false));
        api::open_device(upstream.id.clone()).await.expect("open the upstream demo");
        let names: Vec<String> = traces().await.into_iter().map(|t| t.name).collect();
        assert_eq!(names, ["D0", "D1", "D2", "D3", "D4", "D5", "D6", "D7"]);
        api::open_device(demo.id.clone()).await.expect("open the demo");
        let back = traces().await;
        assert_eq!(back.len(), 16);
        assert_eq!((back[5].name.as_str(), back[5].base_name.as_str()), ("UART RX", "UART"), "{:?}", back[5]);
        // ---- an option change keeps the list in step ----
        let max_height = DeviceOptionValue { choice_value: Some("1X".into()), ..Default::default() };
        let _ = api::set_device_option("max_height".into(), max_height).await;
        assert_eq!(traces().await.len(), 16);
        // ---- a decoder names the channels it reads ----
        assert_eq!((trace(3).await.name.as_str(), trace(3).await.custom), ("3", false));
        // A decoder takes its channels when it decodes: capture first.
        api::start_capture(false).await.expect("start");
        api::wait_for_capture(60_000).await.expect("capture ends");
        let id = api::add_decoder(i2c()).await.expect("add i2c");
        api::wait_for_decoders(60_000).await.expect("decoders finish");
        let (sda, scl) = (trace(3).await, trace(4).await);
        assert_eq!((sda.name.as_str(), sda.base_name.as_str(), sda.custom), ("I²C SDA", "3", false), "{sda:?}");
        assert_eq!(scl.name, "I²C SCL");
        // ---- a typed name wins; clearing it returns to the automatic one ----
        api::set_trace(3, rename("data")).await.unwrap();
        let typed = trace(3).await;
        assert_eq!((typed.name.as_str(), typed.base_name.as_str(), typed.custom), ("data", "data", true));
        api::set_trace(3, rename("")).await.unwrap();
        let cleared = trace(3).await;
        assert_eq!((cleared.name.as_str(), cleared.base_name.as_str(), cleared.custom), ("I²C SDA", "3", false));
        // ---- removing the decoder restores the driver's name ----
        api::remove_decoder(id).await.unwrap();
        assert_eq!((trace(3).await.name.as_str(), trace(4).await.name.as_str()), ("3", "4"));
        // ---- a typed name is cleared back to the driver's name, and a device switch drops it ----
        api::set_trace(2, rename("rx")).await.unwrap();
        assert_eq!(trace(2).await.name, "rx");
        api::set_trace(2, rename("")).await.unwrap();
        assert_eq!((trace(2).await.name.as_str(), trace(2).await.custom), ("2", false));
        api::set_trace(2, rename("rx")).await.unwrap();
        api::open_device(upstream.id.clone()).await.unwrap();
        api::open_device(demo.id.clone()).await.unwrap();
        let again = trace(2).await;
        assert_eq!((again.name.as_str(), again.custom), ("2", false), "{again:?}");
    });
}
