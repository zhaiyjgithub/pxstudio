//! The oscilloscope's math channel on the demo device: availability, the
//! state round trip, every operation, rejections that change nothing, and
//! the render query. One test, because the core is one per process.
use futures_executor::block_on;
use pxstudio_core::{
    api,
    error::PxErrorCode,
    model::{FunctionState, MathOp, MathPatch, TracePatch, WorkMode},
    render,
};

const TIMEOUT: u64 = 60_000;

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

fn patch() -> MathPatch {
    MathPatch::default()
}

async fn state() -> FunctionState {
    api::functions().await.unwrap()
}

async fn expect_rejected(p: MathPatch, code: PxErrorCode) {
    let before = state().await;
    let error = api::set_math(p.clone()).await.unwrap_err();
    assert_eq!(error.code, code, "{p:?}: {error:?}");
    assert_eq!(state().await, before, "a rejected {p:?} changed the state");
}

fn columns() -> Option<render::MathColumns> {
    off_core(|| query(|| render::math_columns(0.0, 1.0, 200)))
}

#[test]
fn demo_dso_math() {
    block_on(async {
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo device");
        api::open_device(demo.id.clone()).await.expect("open the demo");

        // ---- logic mode has no functions ----
        let f = state().await;
        assert!(!f.math.available && !f.math.enabled, "{f:?}");
        expect_rejected(MathPatch { enabled: Some(true), ..patch() }, PxErrorCode::InvalidState).await;
        assert_eq!(columns(), None, "no math in logic mode");

        // ---- oscilloscope mode: available, off, with defaults ----
        api::set_work_mode(WorkMode::Dso).await.expect("dso mode");
        let m = state().await.math;
        assert!(m.available && !m.enabled, "{m:?}");
        assert_eq!(m.sources, vec![0, 1]);
        assert_eq!((m.op, m.source1, m.source2), (MathOp::Add, 0, 1));
        assert!(m.vdivs.len() > 3 && m.vdivs.windows(2).all(|w| w[0] < w[1]), "{:?}", m.vdivs);
        assert!(m.vdivs.contains(&m.vdiv), "{} in {:?}", m.vdiv, m.vdivs);
        assert_eq!(m.unit, "V");
        assert_eq!(m.zero, 0.5);
        // A scale or zero line needs math on.
        expect_rejected(MathPatch { vdiv: Some(m.vdiv), ..patch() }, PxErrorCode::InvalidState).await;
        expect_rejected(MathPatch { zero: Some(0.3), ..patch() }, PxErrorCode::InvalidState).await;
        // An empty patch is a no-op.
        api::set_math(patch()).await.expect("empty patch");
        assert_eq!(state().await.math, m);

        // ---- a capture for the math to work on (one instant capture) ----
        api::start_capture(true).await.unwrap();
        api::wait_for_capture(TIMEOUT).await.unwrap();

        // ---- on: the state follows and the render query answers ----
        api::set_math(MathPatch { enabled: Some(true), ..patch() }).await.expect("math on");
        let on = state().await.math;
        assert!(on.available && on.enabled, "{on:?}");
        assert_eq!((on.op, on.source1, on.source2, on.vdiv, on.zero), (m.op, 0, 1, m.vdiv, 0.5));
        let cols = columns().expect("math data");
        assert!(cols.sample_count > 200, "{}", cols.sample_count);
        assert_eq!((cols.min.len(), cols.max.len()), (200, 200));
        assert_eq!(cols.zero, 0.5);
        assert!(cols.min.iter().zip(&cols.max).all(|(a, b)| !a.is_nan() && !b.is_nan() && a <= b));
        // Far past the data a column is empty.
        let n = cols.sample_count as f64;
        let past = off_core(move || query(|| render::math_columns(n + 10.0, 1.0, 20))).expect("columns past the data");
        assert!(past.min.iter().all(|v| v.is_nan()));
        // An overview column spans a range (the demo's wave swings).
        let overview = off_core(move || query(|| render::math_columns(0.0, n / 50.0, 60))).expect("overview");
        assert!(overview.max[10] - overview.min[10] > 0.0, "{:?}", (overview.min[10], overview.max[10]));
        assert!(overview.min[55].is_nan());
        let add = cols;

        // ---- every operation ----
        for op in [MathOp::Sub, MathOp::Mul, MathOp::Div, MathOp::Add] {
            api::set_math(MathPatch { op: Some(op), ..patch() }).await.unwrap_or_else(|e| panic!("{op:?}: {e:?}"));
            let s = state().await.math;
            assert!(s.enabled && s.op == op, "{s:?}");
            assert!(s.vdivs.contains(&s.vdiv), "{op:?}: {} in {:?}", s.vdiv, s.vdivs);
            let expected = match op {
                MathOp::Add | MathOp::Sub => "V",
                MathOp::Mul => "V*V",
                MathOp::Div => "V/V",
            };
            assert_eq!(s.unit, expected);
            assert!(columns().is_some(), "{op:?} has data");
        }
        // Back to the sum: the same picture as before.
        assert_eq!(columns().expect("sum again").min, add.min);

        // ---- scale and zero line ----
        let s = state().await.math;
        let other = *s.vdivs.iter().find(|v| **v != s.vdiv).unwrap();
        api::set_math(MathPatch { vdiv: Some(other), zero: Some(0.25), ..patch() }).await.expect("scale and zero");
        let s = state().await.math;
        assert_eq!((s.vdiv, s.zero), (other, 0.25));
        let scaled = columns().unwrap();
        assert_eq!(scaled.zero, 0.25);
        assert_ne!(scaled.min, add.min, "the scale and zero line move the trace");

        // ---- rejections change nothing ----
        expect_rejected(MathPatch { vdiv: Some(12345.0), ..patch() }, PxErrorCode::InvalidRequest).await;
        expect_rejected(MathPatch { vdiv: Some(0.5), ..patch() }, PxErrorCode::InvalidRequest).await;
        expect_rejected(MathPatch { vdiv: Some(-1.0), ..patch() }, PxErrorCode::InvalidRequest).await;
        expect_rejected(MathPatch { zero: Some(1.5), ..patch() }, PxErrorCode::InvalidRequest).await;
        expect_rejected(MathPatch { zero: Some(-0.1), ..patch() }, PxErrorCode::InvalidRequest).await;
        expect_rejected(MathPatch { zero: Some(f64::NAN), ..patch() }, PxErrorCode::InvalidRequest).await;
        expect_rejected(MathPatch { sources: Some(vec![0, 7]), ..patch() }, PxErrorCode::ChannelNotFound).await;
        expect_rejected(MathPatch { sources: Some(vec![9, 1]), ..patch() }, PxErrorCode::ChannelNotFound).await;
        expect_rejected(MathPatch { sources: Some(vec![0]), ..patch() }, PxErrorCode::InvalidRequest).await;
        // One bad value stops the whole patch.
        expect_rejected(
            MathPatch { op: Some(MathOp::Sub), sources: Some(vec![0, 7]), zero: Some(0.1), ..patch() },
            PxErrorCode::ChannelNotFound,
        )
        .await;
        expect_rejected(MathPatch { op: Some(MathOp::Sub), zero: Some(2.0), ..patch() }, PxErrorCode::InvalidRequest).await;

        // ---- sources ----
        api::set_math(MathPatch { sources: Some(vec![1, 0]), ..patch() }).await.expect("swap the sources");
        let s = state().await.math;
        assert_eq!((s.source1, s.source2), (1, 0));
        assert!(s.enabled);
        assert_eq!(s.zero, 0.5, "new sources start the zero line over");

        // ---- off keeps the setup; on restores it ----
        api::set_math(MathPatch { zero: Some(0.75), ..patch() }).await.unwrap();
        api::set_math(MathPatch { enabled: Some(false), ..patch() }).await.expect("math off");
        let off = state().await.math;
        assert!(off.available && !off.enabled, "{off:?}");
        assert_eq!(columns(), None, "no math lane while it is off");
        api::set_math(MathPatch { enabled: Some(true), ..patch() }).await.expect("math on again");
        let back = state().await.math;
        assert!(back.enabled);
        assert_eq!((back.source1, back.source2, back.zero), (1, 0, 0.75));
        assert!(columns().is_some());
        // Changing the operation while off keeps it off.
        api::set_math(MathPatch { enabled: Some(false), ..patch() }).await.unwrap();
        api::set_math(MathPatch { op: Some(MathOp::Mul), ..patch() }).await.expect("op while off");
        let s = state().await.math;
        assert!(!s.enabled && s.op == MathOp::Mul, "{s:?}");
        api::set_math(MathPatch { enabled: Some(true), op: Some(MathOp::Add), ..patch() }).await.expect("on with an op");
        assert!(state().await.math.enabled);

        // ---- a channel off ends math ----
        api::set_trace(1, TracePatch { enabled: Some(false), ..TracePatch::default() }).await.expect("channel 1 off");
        let m = state().await.math;
        assert!(!m.available && !m.enabled, "{m:?}");
        assert_eq!(m.sources, vec![0]);
        assert_eq!(columns(), None);
        expect_rejected(MathPatch { enabled: Some(true), ..patch() }, PxErrorCode::InvalidState).await;
        api::set_trace(1, TracePatch { enabled: Some(true), ..TracePatch::default() }).await.expect("channel 1 on");
        let m = state().await.math;
        assert!(m.available && !m.enabled, "math stays off when the channel is back: {m:?}");

        // ---- the mode ends math ----
        api::set_math(MathPatch { enabled: Some(true), ..patch() }).await.expect("math on");
        assert!(state().await.math.enabled);
        api::set_work_mode(WorkMode::Logic).await.unwrap();
        let f = state().await;
        assert!(!f.math.available && !f.math.enabled, "{f:?}");
        assert_eq!(columns(), None);
        expect_rejected(MathPatch { enabled: Some(true), ..patch() }, PxErrorCode::InvalidState).await;
    });
}
