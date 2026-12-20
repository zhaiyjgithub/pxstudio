//! The oscilloscope on the demo device: the timebase list, `set_timebase`,
//! zoom stepping the timebase and the viewport following it. One test,
//! because the core is one per process.
use futures_executor::block_on;
use pxstudio_core::{
    api,
    error::PxErrorCode,
    model::{CaptureState, ChannelConfig, ChannelConfigPatch, Coupling, DsoMeasurementKind, DsoTrigger, TraceKind, TracePatch, WorkMode},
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
        channel_config_checks().await;
        measurement_checks().await;
        trigger_level_checks().await;
        analog_channel_checks().await;
        // analog_channel_checks ends in logic mode.
        let cfg = api::sample_config().await.unwrap();
        assert!(cfg.timebases.is_empty() && cfg.timebase_ns == 0.0);
    });
}

async fn configs() -> Vec<ChannelConfig> {
    api::channel_configs().await.unwrap()
}

async fn expect_rejected(index: i32, patch: ChannelConfigPatch, code: PxErrorCode) {
    let before = configs().await;
    let error = api::set_channel_config(index, patch.clone()).await.unwrap_err();
    assert_eq!(error.code, code, "{patch:?}: {error:?}");
    assert_eq!(configs().await, before, "a rejected {patch:?} changed the configuration");
}

fn patch() -> ChannelConfigPatch {
    ChannelConfigPatch::default()
}

/// The demo in DSO mode: defaults, round trips, rejections, a disabled
/// channel and a change while capturing.
async fn channel_config_checks() {
    let all = configs().await;
    assert_eq!(all.len(), 2, "{all:?}");
    let c0 = all.iter().find(|c| c.index == 0).expect("channel 0").clone();
    assert_eq!(c0.kind, TraceKind::Dso);
    assert!(c0.enabled);
    assert_eq!(c0.vdiv_mv, 1000.0);
    assert_eq!(c0.vdivs_mv, vec![10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0]);
    assert_eq!(c0.coupling, Coupling::Ac);
    assert_eq!(c0.couplings, vec![Coupling::Dc, Coupling::Ac]);
    // The demo starts at 1000 (SR_V(1)); real devices start at 1.
    assert_eq!(c0.factor, 1000.0);
    assert!(c0.factors.contains(&1.0) && c0.factors.contains(&10.0), "{:?}", c0.factors);
    assert_eq!(c0.offset, 128.0);
    assert!(c0.offset_min <= 1.0 && c0.offset_max >= 255.0, "{c0:?}");
    // ---- each setting round-trips; the other channel is untouched ----
    let other = all.iter().find(|c| c.index == 1).unwrap().clone();
    api::set_channel_config(0, ChannelConfigPatch { vdiv_mv: Some(200.0), ..patch() }).await.expect("vdiv");
    assert_eq!(configs().await[0].vdiv_mv, 200.0);
    api::set_channel_config(0, ChannelConfigPatch { offset: Some(100.0), ..patch() }).await.expect("offset");
    assert_eq!(configs().await[0].offset, 100.0);
    api::set_channel_config(0, ChannelConfigPatch { coupling: Some(Coupling::Dc), ..patch() }).await.expect("coupling");
    assert_eq!(configs().await[0].coupling, Coupling::Dc);
    api::set_channel_config(0, ChannelConfigPatch { factor: Some(10.0), ..patch() }).await.expect("factor");
    assert_eq!(configs().await[0].factor, 10.0);
    let now = configs().await;
    assert_eq!((now[0].vdiv_mv, now[0].offset, now[0].coupling, now[0].factor), (200.0, 100.0, Coupling::Dc, 10.0));
    assert_eq!(now[1], other, "channel 1 changed");
    // An empty patch is fine and changes nothing.
    api::set_channel_config(0, patch()).await.expect("empty patch");
    assert_eq!(configs().await, now);
    // ---- rejections change nothing ----
    expect_rejected(0, ChannelConfigPatch { vdiv_mv: Some(123.0), ..patch() }, PxErrorCode::InvalidRequest).await;
    expect_rejected(0, ChannelConfigPatch { vdiv_mv: Some(10.5), ..patch() }, PxErrorCode::InvalidRequest).await;
    expect_rejected(0, ChannelConfigPatch { offset: Some(0.0), ..patch() }, PxErrorCode::InvalidRequest).await;
    expect_rejected(0, ChannelConfigPatch { offset: Some(256.0), ..patch() }, PxErrorCode::InvalidRequest).await;
    expect_rejected(0, ChannelConfigPatch { coupling: Some(Coupling::Gnd), ..patch() }, PxErrorCode::InvalidRequest).await;
    expect_rejected(0, ChannelConfigPatch { factor: Some(3.0), ..patch() }, PxErrorCode::InvalidRequest).await;
    expect_rejected(0, ChannelConfigPatch { factor: Some(-1.0), ..patch() }, PxErrorCode::InvalidRequest).await;
    // One bad value among good ones: nothing is applied.
    expect_rejected(0, ChannelConfigPatch { vdiv_mv: Some(500.0), factor: Some(3.0), ..patch() }, PxErrorCode::InvalidRequest).await;
    expect_rejected(7, ChannelConfigPatch { vdiv_mv: Some(500.0), ..patch() }, PxErrorCode::ChannelNotFound).await;
    // ---- a channel that is off ----
    api::set_trace(1, TracePatch { enabled: Some(false), ..TracePatch::default() }).await.expect("channel 1 off");
    assert!(!configs().await.iter().find(|c| c.index == 1).unwrap().enabled);
    expect_rejected(1, ChannelConfigPatch { vdiv_mv: Some(500.0), ..patch() }, PxErrorCode::InvalidState).await;
    api::set_trace(1, TracePatch { enabled: Some(true), ..TracePatch::default() }).await.expect("channel 1 on");
    // ---- changing while capturing ----
    api::start_capture(false).await.expect("dso capture");
    for _ in 0..100 {
        if api::capture_status().await.unwrap().have_data {
            break;
        }
        pxstudio_core::core::delay(100).await;
    }
    api::set_channel_config(0, ChannelConfigPatch { vdiv_mv: Some(500.0), coupling: Some(Coupling::Ac), ..patch() })
        .await
        .expect("change while running");
    let running = configs().await;
    assert_eq!((running[0].vdiv_mv, running[0].coupling), (500.0, Coupling::Ac));
    api::stop_capture().await.expect("stop");
    api::wait_for_capture(TIMEOUT).await.expect("dso capture ends");
    // The demo's instant capture refuses it (when it is still running).
    api::start_capture(true).await.expect("instant capture");
    if let Err(e) = api::set_channel_config(0, ChannelConfigPatch { vdiv_mv: Some(100.0), ..patch() }).await {
        assert_eq!(e.code, PxErrorCode::CaptureInProgress);
    }
    api::wait_for_capture(TIMEOUT).await.expect("instant capture ends");
}

/// Data-acquisition mode lists vdiv, coupling and offset the same way, and
/// logic mode has none.
async fn analog_channel_checks() {
    api::set_work_mode(WorkMode::Analog).await.expect("analog mode");
    let all = configs().await;
    assert!(!all.is_empty(), "{all:?}");
    assert!(all.iter().all(|c| c.kind == TraceKind::Analog), "{all:?}");
    let c = all[0].clone();
    assert!(c.vdivs_mv.contains(&c.vdiv_mv) && !c.couplings.is_empty(), "{c:?}");
    let next_vdiv = *c.vdivs_mv.iter().find(|v| **v != c.vdiv_mv).unwrap();
    api::set_channel_config(c.index, ChannelConfigPatch { vdiv_mv: Some(next_vdiv), offset: Some(90.0), ..patch() })
        .await
        .expect("analog vdiv and offset");
    let now = configs().await.into_iter().find(|x| x.index == c.index).unwrap();
    assert_eq!((now.vdiv_mv, now.offset), (next_vdiv, 90.0), "{now:?}");
    let coupling = if now.coupling == Coupling::Dc { Coupling::Ac } else { Coupling::Dc };
    api::set_channel_config(c.index, ChannelConfigPatch { coupling: Some(coupling), factor: Some(5.0), ..patch() })
        .await
        .expect("analog coupling and factor");
    let now = configs().await.into_iter().find(|x| x.index == c.index).unwrap();
    assert_eq!((now.coupling, now.factor), (coupling, 5.0), "{now:?}");
    expect_rejected(c.index, ChannelConfigPatch { vdiv_mv: Some(3.0), ..patch() }, PxErrorCode::InvalidRequest).await;
    api::set_work_mode(WorkMode::Logic).await.unwrap();
    assert!(configs().await.is_empty());
    let error = api::set_channel_config(0, ChannelConfigPatch { vdiv_mv: Some(500.0), ..patch() }).await.unwrap_err();
    assert_eq!(error.code, PxErrorCode::InvalidState);
    let error = api::dso_auto_set(0).await.unwrap_err();
    assert_eq!(error.code, PxErrorCode::InvalidState, "auto set is an oscilloscope function");
    assert!(api::dso_measurements().await.unwrap().is_empty(), "logic mode has no DSO measurements");
}

async fn dso_trigger() -> DsoTrigger {
    api::trigger_state().await.unwrap().dso
}

/// Waits for the first frame of a running capture.
async fn wait_for_data() {
    for _ in 0..100 {
        if api::capture_status().await.unwrap().have_data {
            return;
        }
        pxstudio_core::core::delay(100).await;
    }
    panic!("no data arrived");
}

/// The trigger level, auto set and the level in a saved file. Ends with the
/// demo open again in logic mode.
async fn trigger_level_checks() {
    // A 1x probe at 500 mV/div: ten divisions are 5 V over the offset counts.
    api::set_channel_config(0, ChannelConfigPatch { vdiv_mv: Some(500.0), factor: Some(1.0), ..patch() })
        .await
        .expect("500 mV, 1x");
    let cfg = configs().await.into_iter().find(|c| c.index == 0).unwrap();
    let step = cfg.vdiv_mv * cfg.factor * 10.0 / (cfg.offset_max - cfg.offset_min);
    let state = dso_trigger().await;
    assert!(state.level_min < state.level_max, "{state:?}");
    assert!(state.level >= state.level_min - step && state.level <= state.level_max + step, "{state:?}");
    // Sending back what was read changes nothing.
    api::set_dso_trigger(state.clone()).await.expect("the same trigger");
    assert_eq!(dso_trigger().await, state);
    // ---- the level round-trips, within one offset count ----
    let want = if state.level + 300.0 <= state.level_max { state.level + 300.0 } else { state.level - 300.0 };
    api::set_dso_trigger(DsoTrigger { level: want, ..state.clone() }).await.expect("set the level");
    let now = dso_trigger().await;
    assert!((now.level - want).abs() <= step, "{} vs {want}, step {step}", now.level);
    assert_ne!(now.level, state.level);
    assert_eq!((now.position, now.source, now.slope, now.channel), (state.position, state.source, state.slope, state.channel));
    // ---- rejections change nothing, also the other fields of the same call ----
    for (what, level) in [
        ("above the range", state.level_max + 10.0 * step),
        ("below the range", state.level_min - 10.0 * step),
        ("NaN", f64::NAN),
        ("infinite", f64::INFINITY),
    ] {
        let position = if now.position == 30 { 31 } else { 30 };
        let error = api::set_dso_trigger(DsoTrigger { level, position, ..now.clone() }).await.unwrap_err();
        assert!(matches!(error.code, PxErrorCode::InvalidRequest), "{what}: {error:?}");
        assert_eq!(dso_trigger().await, now, "{what} changed the trigger");
    }
    // ---- it follows the volts per division (counts stay, volts scale) ----
    api::set_channel_config(0, ChannelConfigPatch { vdiv_mv: Some(1000.0), ..patch() }).await.unwrap();
    let wider = dso_trigger().await;
    assert!(wider.level_max - wider.level_min > now.level_max - now.level_min, "{wider:?} vs {now:?}");
    // ---- auto set: refused when stopped ----
    let error = api::dso_auto_set(0).await.unwrap_err();
    assert_eq!(error.code, PxErrorCode::CaptureNotStarted, "{error:?}");
    api::start_capture(false).await.expect("dso capture");
    wait_for_data().await;
    // The level changes while the scope runs.
    let running = dso_trigger().await;
    let other = if running.level + 200.0 <= running.level_max { running.level + 200.0 } else { running.level - 200.0 };
    api::set_dso_trigger(DsoTrigger { level: other, ..running.clone() }).await.expect("level while running");
    assert_ne!(dso_trigger().await.level, running.level);
    let error = api::dso_auto_set(7).await.unwrap_err();
    assert_eq!(error.code, PxErrorCode::ChannelNotFound, "{error:?}");
    api::dso_auto_set(0).await.expect("auto set");
    assert!(configs().await.iter().any(|c| c.index == 0 && c.auto_set), "the auto set should be running");
    // It runs for at most 10 s (DsoSignal::AutoTime).
    let mut ended = false;
    for _ in 0..300 {
        let c = configs().await;
        if !c.iter().any(|c| c.auto_set) {
            ended = true;
            break;
        }
        pxstudio_core::core::delay(100).await;
    }
    assert!(ended, "the auto set did not end");
    let after = dso_trigger().await;
    assert!(after.level.is_finite() && after.level >= after.level_min - step && after.level <= after.level_max + step, "{after:?}");
    let c0 = configs().await.into_iter().find(|c| c.index == 0).unwrap();
    assert!(c0.vdivs_mv.contains(&c0.vdiv_mv), "{c0:?}");
    assert!(api::sample_config().await.unwrap().timebases.contains(&api::sample_config().await.unwrap().timebase_ns));
    api::stop_capture().await.expect("stop");
    api::wait_for_capture(TIMEOUT).await.expect("dso capture ends");
    // ---- the level is saved with the file and shown when it is opened ----
    api::set_dso_trigger(DsoTrigger { level: want, ..dso_trigger().await }).await.expect("set the level again");
    let saved_level = dso_trigger().await.level;
    api::start_capture(true).await.expect("instant capture");
    api::wait_for_capture(TIMEOUT).await.expect("capture ends");
    let dir = std::env::temp_dir().join(format!("pxstudio-core-dso-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("scope.dsl").to_string_lossy().into_owned();
    api::save(path.clone(), |_| {}).await.expect("save");
    api::open_file(path).await.expect("open the saved file");
    api::wait_for_capture(TIMEOUT).await.expect("the file is read");
    let file = dso_trigger().await;
    assert_eq!(file.level, saved_level, "the saved level comes back: {file:?}");
    let devices = api::devices().await.unwrap();
    let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo device");
    api::open_device(demo.id.clone()).await.expect("back to the demo");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The automatic measurements of a running scope.
async fn measurement_checks() {
    api::set_channel_config(0, ChannelConfigPatch { vdiv_mv: Some(1000.0), factor: Some(1.0), ..patch() })
        .await
        .expect("1 V/div, 1x");
    api::start_capture(false).await.expect("dso capture");
    wait_for_data().await;
    let mut measurements = Vec::new();
    for _ in 0..100 {
        measurements = api::dso_measurements().await.unwrap();
        if measurements.iter().any(|m| m.channel == 0 && m.value.is_some()) {
            break;
        }
        pxstudio_core::core::delay(100).await;
    }
    api::stop_capture().await.expect("stop");
    api::wait_for_capture(TIMEOUT).await.expect("dso capture ends");
    let value = |channel: i32, kind: DsoMeasurementKind| {
        let found: Vec<_> = measurements.iter().filter(|m| m.channel == channel && m.kind == kind).collect();
        assert_eq!(found.len(), 1, "{kind:?} on channel {channel}: {found:?}");
        found[0].value
    };
    // One entry per enabled channel and kind.
    assert_eq!(measurements.len(), 2 * 20, "{measurements:?}");
    let with_value: Vec<_> = measurements.iter().filter(|m| m.channel == 0 && m.value.is_some()).map(|m| m.kind).collect();
    println!("channel 0 has values for {with_value:?}");
    assert!(measurements.iter().filter_map(|m| m.value).all(f64::is_finite));
    let (vp2p, vmax, vmin) = (
        value(0, DsoMeasurementKind::PeakToPeak).expect("peak to peak"),
        value(0, DsoMeasurementKind::Maximum).expect("maximum"),
        value(0, DsoMeasurementKind::Minimum).expect("minimum"),
    );
    assert!(vp2p > 0.0 && vmax > vmin, "{vp2p} {vmax} {vmin}");
    assert!((vp2p - (vmax - vmin)).abs() <= vp2p.abs() * 1e-6 + 1e-9, "{vp2p} vs {vmax} - {vmin}");
    // A frequency comes with its period.
    if let (Some(f), Some(p)) = (value(0, DsoMeasurementKind::Frequency), value(0, DsoMeasurementKind::Period)) {
        assert!((f * p - 1.0).abs() < 1e-6, "{f} Hz, {p} s");
    }
}
