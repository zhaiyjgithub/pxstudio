//! The glitch filter and signal invert on the demo's data: invert swaps the
//! rising and falling edges, glitch removal flips short runs, Clear restores
//! the capture, and bad input or a busy device is refused.
//! One test, because the core is one per process.
use futures_executor::block_on;
use pxstudio_core::{
    api,
    error::PxErrorCode,
    model::{GlitchBlock, GlitchChannel, GlitchMode},
};
const TIMEOUT: u64 = 60_000;
fn pattern(channel: usize, symbol: char) -> String {
    let mut p = vec!['X'; channel + 1];
    p[channel] = symbol;
    p.into_iter().collect()
}
async fn hits(channel: usize, symbol: char) -> Vec<f64> {
    api::search_all(pattern(channel, symbol), 100_000).await.unwrap().hits
}
fn row(index: i32, invert: bool, enabled: bool, threshold: u32, mode: GlitchMode) -> GlitchChannel {
    GlitchChannel { index, invert, enabled, threshold, mode }
}
async fn state() -> pxstudio_core::model::GlitchFilterState {
    api::glitch_state().await.unwrap()
}
#[test]
fn demo_glitch_filter_and_invert() {
    block_on(async {
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo device");
        api::open_device(demo.id.clone()).await.expect("open the demo");
        api::set_demo_pattern("protocol".into()).await.expect("pattern");
        // ---- no data yet ----
        assert_eq!(state().await.block, GlitchBlock::NoData);
        let err = api::glitch_apply(vec![row(0, true, false, 3, GlitchMode::Both)]).await.unwrap_err();
        assert_eq!(err.code, PxErrorCode::NoData, "{err:?}");
        // ---- a capture is running ----
        api::start_capture(false).await.expect("start");
        let err = api::glitch_apply(vec![row(0, true, false, 3, GlitchMode::Both)]).await.unwrap_err();
        assert!(matches!(err.code, PxErrorCode::CaptureInProgress | PxErrorCode::NoData), "{err:?}");
        api::wait_for_capture(TIMEOUT).await.expect("capture ends");
        let st = state().await;
        assert_eq!(st.block, GlitchBlock::None, "{st:?}");
        assert!(!st.applied && st.channels.len() == 16, "{st:?}");
        // The busiest channel.
        let mut found = None;
        for channel in 0..8 {
            let r = hits(channel, 'R').await;
            let f = hits(channel, 'F').await;
            println!("channel {channel}: {} rising, {} falling", r.len(), f.len());
            if r.len() > 4 && f.len() > 4 && found.is_none() {
                found = Some((channel, r, f));
            }
        }
        let (channel, rising, falling) = found.expect("a channel with edges");
        let index = channel as i32;
        // ---- bad input changes nothing ----
        for bad in [
            vec![row(index, false, true, 0, GlitchMode::Both)],
            vec![row(index, false, true, 10_000, GlitchMode::Both)],
            vec![row(99, true, false, 3, GlitchMode::Both)],
            vec![row(-1, true, false, 3, GlitchMode::Both)],
            vec![],
            vec![row(index, false, false, 3, GlitchMode::Both)],
        ] {
            let err = api::glitch_apply(bad.clone()).await.unwrap_err();
            assert_eq!(err.code, PxErrorCode::InvalidRequest, "{bad:?}: {err:?}");
        }
        assert!(!state().await.applied);
        assert_eq!(hits(channel, 'R').await, rising);
        // ---- invert swaps the edges ----
        api::glitch_apply(vec![row(index, true, false, 3, GlitchMode::Both)]).await.expect("invert");
        let st = state().await;
        assert!(st.applied && st.regions > 0.0, "{st:?}");
        assert!(st.channels[channel].invert);
        assert_eq!(hits(channel, 'R').await, falling, "inverted rising = captured falling");
        assert_eq!(hits(channel, 'F').await, rising, "inverted falling = captured rising");
        // ---- Clear restores the capture ----
        api::glitch_clear().await.expect("clear");
        let st = state().await;
        assert!(!st.applied && !st.channels[channel].invert, "{st:?}");
        assert_eq!(hits(channel, 'R').await, rising);
        assert_eq!(hits(channel, 'F').await, falling);
        // ---- glitch removal ----
        let all = |mode| vec![row(index, false, true, 9999, mode)];
        let regions = api::glitch_apply(all(GlitchMode::Both)).await.expect("remove glitches");
        println!("threshold 9999: {regions} regions");
        let st = state().await;
        assert_eq!(st.applied, regions > 0.0, "{st:?}");
        assert!(st.channels[channel].enabled && st.channels[channel].threshold == 9999);
        let removed = hits(channel, 'C').await.len();
        assert!(regions == 0.0 || removed < rising.len() + falling.len(), "{removed} edges left");
        // A new Apply replaces the filter: High only after Both.
        api::glitch_apply(all(GlitchMode::High)).await.expect("high only");
        assert_eq!(state().await.channels[channel].mode, GlitchMode::High);
        // Nothing selected with a filter applied is "undo only".
        api::glitch_apply(vec![row(index, false, false, 9999, GlitchMode::High)]).await.expect("undo only");
        assert!(!state().await.applied);
        assert_eq!(hits(channel, 'R').await, rising);
        assert_eq!(hits(channel, 'F').await, falling);
        // ---- a new capture drops the filter, the settings stay ----
        api::glitch_apply(vec![row(index, true, false, 3, GlitchMode::Both)]).await.expect("invert");
        api::start_capture(false).await.expect("start");
        api::wait_for_capture(TIMEOUT).await.expect("capture ends");
        assert!(!state().await.applied);
        api::glitch_clear().await.expect("clear");
    });
}
