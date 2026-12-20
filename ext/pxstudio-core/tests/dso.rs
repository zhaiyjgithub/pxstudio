//! The oscilloscope on the demo device: the timebase list, `set_timebase`,
//! zoom stepping the timebase and the viewport following it. One test,
//! because the core is one per process.
use futures_executor::block_on;
use pxstudio_core::{
    api,
    error::PxErrorCode,
    model::{CaptureState, WorkMode},
};
const TIMEOUT: u64 = 60_000;
/// The time the ten divisions span, in seconds.
async fn view_time() -> f64 {
    let v = api::view_state().await.unwrap();
    v.scale * v.width
}
async fn timebase() -> f64 {
    api::sample_config().await.unwrap().timebase_ns
}
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= b.abs() * 1e-9
}
#[test]
fn demo_dso_timebase_and_zoom() {
    block_on(async {
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo device");
        api::open_device(demo.id.clone()).await.expect("open the demo");
        // ---- logic mode has no timebase ----
        let cfg = api::sample_config().await.unwrap();
        assert!(cfg.timebases.is_empty() && cfg.timebase_ns == 0.0, "{cfg:?}");
        let error = api::set_timebase(1_000).await.unwrap_err();
        assert_eq!(error.code, PxErrorCode::InvalidState);
        // ---- the list ----
        api::set_work_mode(WorkMode::Dso).await.expect("dso mode");
        let cfg = api::sample_config().await.unwrap();
        println!("{} timebases, {} ns now, rate {}", cfg.timebases.len(), cfg.timebase_ns, cfg.sample_rate);
        let list = cfg.timebases.clone();
        assert!(list.len() > 10, "{list:?}");
        assert!(list.windows(2).all(|w| w[0] > w[1]), "descending: {list:?}");
        assert_eq!(list[0], 10e9);
        assert_eq!(*list.last().unwrap(), 10.0);
        assert!(list.contains(&500.0) && list.contains(&cfg.timebase_ns), "{list:?}");
        // The view shows ten divisions (viewState tracks the timebase).
        let now = timebase().await;
        // ---- setTimebase ----
        let target = list[list.len() / 2];
        assert_ne!(target, now);
        api::set_timebase(target as u64).await.expect("set the timebase");
        assert_eq!(timebase().await, target);
        assert!(close(view_time().await, target * 10.0 / 1e9), "{} vs {}", view_time().await, target);
        let spp = api::view_state().await.unwrap().samples_per_pixel;
        let rate = api::sample_config().await.unwrap().sample_rate;
        assert!(rate > 0.0 && close(spp, rate * api::view_state().await.unwrap().scale));
        // ---- rejections change nothing ----
        let before = (api::sample_config().await.unwrap(), api::view_state().await.unwrap());
        for ns in [0u64, 7, target as u64 + 1, 20_000_000_000] {
            let error = api::set_timebase(ns).await.unwrap_err();
            assert_eq!(error.code, PxErrorCode::InvalidRequest, "{ns}");
        }
        let after = (api::sample_config().await.unwrap(), api::view_state().await.unwrap());
        assert_eq!(before, after, "a rejected timebase changed the state");
        // ---- zoom steps the timebase ----
        let at = list.iter().position(|t| *t == target).unwrap();
        api::set_timebase(list[at] as u64).await.unwrap();
        api::zoom(1.0, None).await.expect("zoom in");
        assert_eq!(timebase().await, list[at + 1], "zoom in is a shorter time per division");
        assert!(close(view_time().await, list[at + 1] * 10.0 / 1e9));
        api::zoom(-1.0, None).await.expect("zoom out");
        api::zoom(-1.0, None).await.expect("zoom out");
        assert_eq!(timebase().await, list[at - 1], "zoom out is a longer one");
        assert!(close(view_time().await, list[at - 1] * 10.0 / 1e9));
        // Small steps do not move it.
        api::zoom(0.2, None).await.unwrap();
        assert_eq!(timebase().await, list[at - 1]);
        // The ends of the list stay put.
        api::set_timebase(*list.last().unwrap() as u64).await.unwrap();
        api::zoom(1.0, None).await.unwrap();
        assert_eq!(timebase().await, *list.last().unwrap());
        api::set_timebase(list[0] as u64).await.unwrap();
        api::zoom(-1.0, None).await.unwrap();
        assert_eq!(timebase().await, list[0]);
        // ---- fit keeps the timebase scale ----
        api::set_timebase(list[at] as u64).await.unwrap();
        let fitted = api::zoom_fit().await.expect("fit");
        assert_eq!(timebase().await, list[at]);
        assert!(close(fitted.scale * fitted.width, list[at] * 10.0 / 1e9), "{fitted:?}");
        assert_eq!(fitted.offset, 0.0);
        // ---- a capture still runs after a change; an instant one refuses it ----
        api::set_timebase(500).await.unwrap();
        api::start_capture(false).await.expect("dso capture");
        for _ in 0..100 {
            if api::capture_status().await.unwrap().have_data {
                break;
            }
            pxstudio_core::core::delay(100).await;
        }
        api::stop_capture().await.expect("stop");
        let status = api::wait_for_capture(TIMEOUT).await.expect("dso capture ends");
        assert_eq!(status.state, CaptureState::Stopped, "{status:?}");
        api::start_capture(true).await.expect("instant capture");
        let error = api::set_timebase(list[at] as u64).await;
        // The instant demo capture may already be over; if not, it is refused.
        if let Err(e) = error {
            assert_eq!(e.code, PxErrorCode::CaptureInProgress);
        }
        api::wait_for_capture(TIMEOUT).await.expect("instant capture ends");
        api::set_work_mode(WorkMode::Logic).await.unwrap();
        let cfg = api::sample_config().await.unwrap();
        assert!(cfg.timebases.is_empty() && cfg.timebase_ns == 0.0);
    });
}
