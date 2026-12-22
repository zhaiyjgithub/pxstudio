//! The display options on the demo device: PXTOOL's defaults, a round trip,
//! and auto scroll against a rolling (loop) capture, where the view follows
//! the newest data when it is on and stays at the left when it is off.
//! One test, because the core is one per process.
use std::time::{Duration, Instant};

use futures_executor::block_on;
use pxstudio_core::{
    api,
    model::{CollectMode, DisplayOptions},
};

fn options(auto_scroll: bool, trig_pos_middle: bool, used_abort_data: bool) -> DisplayOptions {
    DisplayOptions { auto_scroll, trig_pos_middle, used_abort_data }
}

/// Runs a loop capture for about `ms` and returns the view's offset at the end.
async fn offset_after(ms: u64) -> f64 {
    api::start_capture(false).await.expect("start the loop capture");
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
        let _ = api::view_state().await.unwrap();
    }
    let offset = api::view_state().await.unwrap().offset;
    api::stop_capture().await.expect("stop");
    api::wait_for_capture(60_000).await.expect("the capture ends");
    offset
}

#[test]
fn display_options_and_auto_scroll() {
    block_on(async {
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo device");
        api::open_device(demo.id.clone()).await.expect("open the demo");
        // ---- PXTOOL's defaults, then a round trip ----
        assert_eq!(api::display_options().await.unwrap(), options(true, true, false));
        api::set_display_options(options(false, false, true)).await.unwrap();
        assert_eq!(api::display_options().await.unwrap(), options(false, false, true));
        api::set_display_options(options(true, true, false)).await.unwrap();
        assert_eq!(api::display_options().await.unwrap(), options(true, true, false));
        // ---- auto scroll: a rolling capture with a narrow view ----
        // A loop capture needs the demo's random pattern (the core falls back to Single otherwise).
        api::set_demo_pattern("random".into()).await.expect("random pattern");
        api::set_collect_mode(CollectMode::Loop).await.expect("loop mode");
        let result = async {
            let rate = api::sample_config().await.unwrap().sample_rate.max(1.0);
            api::set_view_width(600).await.unwrap();
            // Ten samples per pixel: far less data fills the view than a second of capture brings.
            api::set_scale_offset(10.0 / rate, 0).await.unwrap();
            api::set_display_options(options(false, true, false)).await.unwrap();
            let off = offset_after(1500).await;
            assert_eq!(off, 0.0, "auto scroll off leaves the view at the left");
            api::set_scale_offset(10.0 / rate, 0).await.unwrap();
            api::set_display_options(options(true, true, false)).await.unwrap();
            let on = offset_after(1500).await;
            assert!(on > 0.0, "auto scroll on follows the newest data, offset {on}");
        }
        .await;
        api::set_collect_mode(CollectMode::Single).await.expect("restore single");
        api::set_display_options(options(true, true, false)).await.unwrap();
        result
    });
}
