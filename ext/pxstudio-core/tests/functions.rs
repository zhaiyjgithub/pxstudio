//! The oscilloscope's math channel and FFT on the demo device: availability,
//! the state round trip, every operation, rejections that change nothing,
//! and the render queries. One test, because the core is one per process.
use futures_executor::block_on;
use pxstudio_core::{
    api,
    error::PxErrorCode,
    model::{
        FftPatch, FftState, FftWindow, FftYMode, FunctionState, MathOp, MathPatch, TracePatch, WorkMode, XyPatch, XyState,
    },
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

fn fft_patch() -> FftPatch {
    FftPatch::default()
}
async fn fft() -> FftState {
    state().await.fft
}
async fn expect_fft_rejected(p: FftPatch, code: PxErrorCode) {
    let before = state().await;
    let error = api::set_fft(p.clone()).await.unwrap_err();
    assert_eq!(error.code, code, "{p:?}: {error:?}");
    assert_eq!(state().await, before, "a rejected {p:?} changed the state");
}
fn spectrum() -> Option<render::SpectrumColumns> {
    off_core(|| query(|| render::spectrum(300)))
}
fn xy_patch() -> XyPatch {
    XyPatch::default()
}
async fn xy() -> XyState {
    state().await.xy
}
async fn expect_xy_rejected(p: XyPatch, code: PxErrorCode) {
    let before = state().await;
    let error = api::set_xy(p.clone()).await.unwrap_err();
    assert_eq!(error.code, code, "{p:?}: {error:?}");
    assert_eq!(state().await, before, "a rejected {p:?} changed the state");
}
fn xy_points(max: u32) -> Option<render::XyPoints> {
    off_core(move || query(|| render::xy_points(max)))
}
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}

/// The FFT section of the test: options, source switching, rejections, the
/// spectrum and its zoom. Runs in oscilloscope mode with both channels on.
async fn fft_section() {
    api::start_capture(true).await.unwrap();
    api::wait_for_capture(TIMEOUT).await.unwrap();
    // ---- off, with PXTOOL's option lists ----
    let f = fft().await;
    assert!(f.available && !f.enabled, "{f:?}");
    assert_eq!((f.source, f.sources.clone()), (0, vec![0, 1]));
    assert!(f.lengths.len() >= 2 && f.lengths[0] == 1024.0, "{:?}", f.lengths);
    assert!(f.lengths.windows(2).all(|w| w[1] == w[0] * 2.0), "{:?}", f.lengths);
    assert_eq!(f.length, *f.lengths.last().unwrap(), "the dialog starts at the longest length");
    assert_eq!(f.intervals[0], 1.0);
    assert!(f.intervals.windows(2).all(|w| w[1] == w[0] * 2.0), "{:?}", f.intervals);
    assert_eq!(f.interval, 1.0);
    assert_eq!((f.window, f.dc_ignored, f.y_mode, f.dbv_range), (FftWindow::Rectangle, true, FftYMode::Linear, 100.0));
    assert_eq!(f.dbv_ranges, vec![100.0, 120.0, 150.0, 200.0]);
    assert_eq!((f.scale, f.offset), (1.0, 0.0));
    assert!(f.bin_hz > 0.0 && close(f.nyquist_hz, f.bin_hz * f.length / 2.0), "{f:?}");
    assert_eq!(spectrum(), None, "no spectrum while it is off");
    // The view needs the FFT on, and so does a scale or offset change.
    assert_eq!(api::fft_zoom(1.0, 0.5).await.unwrap_err().code, PxErrorCode::InvalidState);
    assert_eq!(api::fft_pan(0.5).await.unwrap_err().code, PxErrorCode::InvalidState);
    assert_eq!(api::fft_zoom_fit().await.unwrap_err().code, PxErrorCode::InvalidState);
    api::set_fft(fft_patch()).await.expect("an empty patch");
    assert_eq!(fft().await, f);
    // ---- on, with a short transform so the demo's buffer is enough ----
    let len = f.lengths[0];
    api::set_fft(FftPatch { enabled: Some(true), length: Some(len), ..fft_patch() }).await.expect("fft on");
    let on = fft().await;
    assert!(on.enabled && on.length == len && on.source == 0, "{on:?}");
    assert!(on.intervals.contains(&on.interval), "{:?}", on.intervals);
    assert!(on.intervals.len() > f.intervals.len(), "a shorter length allows more intervals");
    let sp = spectrum().expect("a spectrum of the stopped capture");
    assert_eq!((sp.min.len(), sp.max.len()), (300, 300));
    let peak = sp.max.iter().cloned().filter(|v| v.is_finite()).fold(0.0f32, f32::max);
    assert!(peak > 0.0 && peak.is_finite(), "{peak}");
    assert!(sp.min.iter().zip(&sp.max).all(|(a, b)| a.is_nan() && b.is_nan() || a <= b));
    assert!(sp.vmax > 0.0 && sp.dc_ignored && sp.y_mode == 0);
    assert!(close(sp.bin_hz, on.bin_hz) && close(sp.nyquist_hz, on.nyquist_hz), "{sp:?} {on:?}");
    assert!(close(sp.nyquist_hz, sp.bin_hz * len / 2.0));
    assert_eq!((sp.scale, sp.offset), (1.0, 0.0));
    // ---- every option round trips ----
    let all = FftPatch {
        window: Some(FftWindow::Hann),
        dc_ignored: Some(false),
        y_mode: Some(FftYMode::Dbv),
        dbv_range: Some(150.0),
        interval: Some(2.0),
        ..fft_patch()
    };
    api::set_fft(all).await.expect("every option");
    let s = fft().await;
    assert!(s.enabled && s.window == FftWindow::Hann && !s.dc_ignored, "{s:?}");
    assert_eq!((s.y_mode, s.dbv_range, s.interval, s.length), (FftYMode::Dbv, 150.0, 2.0, len));
    assert!(close(s.bin_hz, on.bin_hz / 2.0), "half the bin step at interval 2: {} {}", s.bin_hz, on.bin_hz);
    let dbv = spectrum().expect("dbv spectrum");
    assert_eq!((dbv.y_mode, dbv.dbv_range, dbv.dc_ignored), (1, 150, false));
    for w in [FftWindow::Hamming, FftWindow::Blackman, FftWindow::FlatTop, FftWindow::Rectangle] {
        api::set_fft(FftPatch { window: Some(w), ..fft_patch() }).await.unwrap();
        assert_eq!(fft().await.window, w);
        assert!(spectrum().is_some());
    }
    // A longer length keeps the interval when it still fits.
    let longest = *f.lengths.last().unwrap();
    api::set_fft(FftPatch { length: Some(longest), ..fft_patch() }).await.expect("the longest length");
    let l = fft().await;
    assert_eq!(l.length, longest);
    assert!(l.intervals.contains(&l.interval), "{} in {:?}", l.interval, l.intervals);
    api::set_fft(FftPatch { length: Some(len), interval: Some(1.0), ..fft_patch() }).await.unwrap();
    // ---- one source at a time ----
    api::set_fft(FftPatch { source: Some(1), ..fft_patch() }).await.expect("move to channel 1");
    let moved = fft().await;
    assert!(moved.enabled && moved.source == 1, "{moved:?}");
    assert!(spectrum().is_some(), "the spectrum of channel 1");
    api::set_fft(FftPatch { enabled: Some(false), ..fft_patch() }).await.expect("off");
    assert!(!fft().await.enabled);
    assert_eq!(spectrum(), None, "channel 0 was turned off when channel 1 came on");
    api::set_fft(FftPatch { enabled: Some(true), source: Some(0), ..fft_patch() }).await.expect("back to channel 0");
    assert!(fft().await.enabled && fft().await.source == 0);
    // ---- rejections change nothing ----
    let lengths = f.lengths.clone();
    expect_fft_rejected(FftPatch { length: Some(1000.0), ..fft_patch() }, PxErrorCode::InvalidRequest).await;
    expect_fft_rejected(FftPatch { length: Some(lengths.last().unwrap() * 2.0), ..fft_patch() }, PxErrorCode::InvalidRequest).await;
    expect_fft_rejected(FftPatch { length: Some(1024.5), ..fft_patch() }, PxErrorCode::InvalidRequest).await;
    expect_fft_rejected(FftPatch { length: Some(f64::NAN), ..fft_patch() }, PxErrorCode::InvalidRequest).await;
    expect_fft_rejected(FftPatch { length: Some(-1024.0), ..fft_patch() }, PxErrorCode::InvalidRequest).await;
    let current = fft().await;
    let too_large = current.intervals.last().unwrap() * 2.0;
    expect_fft_rejected(FftPatch { interval: Some(too_large), ..fft_patch() }, PxErrorCode::InvalidRequest).await;
    expect_fft_rejected(FftPatch { interval: Some(3.0), ..fft_patch() }, PxErrorCode::InvalidRequest).await;
    expect_fft_rejected(FftPatch { interval: Some(0.0), ..fft_patch() }, PxErrorCode::InvalidRequest).await;
    expect_fft_rejected(FftPatch { interval: Some(f64::INFINITY), ..fft_patch() }, PxErrorCode::InvalidRequest).await;
    // An interval that fits the old length but not the new one.
    let long_max = *l.intervals.last().unwrap();
    expect_fft_rejected(FftPatch { length: Some(longest), interval: Some(long_max * 2.0), ..fft_patch() }, PxErrorCode::InvalidRequest).await;
    expect_fft_rejected(FftPatch { dbv_range: Some(130.0), ..fft_patch() }, PxErrorCode::InvalidRequest).await;
    expect_fft_rejected(FftPatch { dbv_range: Some(-100.0), ..fft_patch() }, PxErrorCode::InvalidRequest).await;
    expect_fft_rejected(FftPatch { source: Some(7), ..fft_patch() }, PxErrorCode::ChannelNotFound).await;
    // One bad value stops the whole patch.
    expect_fft_rejected(
        FftPatch { window: Some(FftWindow::FlatTop), y_mode: Some(FftYMode::Dbv), dbv_range: Some(99.0), ..fft_patch() },
        PxErrorCode::InvalidRequest,
    )
    .await;
    // ---- zoom, pan and fit ----
    api::fft_zoom_fit().await.unwrap();
    api::fft_zoom(1.0, 0.5).await.expect("zoom in");
    let z = fft().await;
    assert!(close(z.scale, 2.0 / 3.0) && close(z.offset, 1.0 / 6.0), "{z:?}");
    let sz = spectrum().unwrap();
    assert!(close(sz.scale, z.scale) && close(sz.offset, z.offset));
    assert!(close(sz.first_bin, len / 2.0 * z.offset) && close(sz.bins_per_column, len / 2.0 * z.scale / 300.0), "{sz:?}");
    api::fft_zoom(100.0, 0.0).await.expect("zoom in to the limit");
    let narrow = fft().await;
    assert!(narrow.scale < 0.2 && narrow.scale >= 100.0 / len - 1e-12, "{narrow:?}");
    assert!(narrow.offset >= 0.0 && narrow.offset <= 1.0 - narrow.scale + 1e-12);
    api::fft_pan(1000.0).await.expect("pan right");
    let right = fft().await;
    assert!(close(right.offset, 1.0 - right.scale), "{right:?}");
    api::fft_pan(-1000.0).await.expect("pan left");
    assert_eq!(fft().await.offset, 0.0);
    api::fft_pan(0.5).await.unwrap();
    assert!(close(fft().await.offset, 0.5 * narrow.scale));
    api::fft_zoom(-100.0, 0.5).await.expect("zoom out");
    let out = fft().await;
    assert_eq!((out.scale, out.offset), (1.0, 0.0));
    api::fft_zoom(2.0, 0.5).await.unwrap();
    api::fft_zoom_fit().await.expect("fit");
    let fit = fft().await;
    assert_eq!((fit.scale, fit.offset), (1.0, 0.0));
    // ---- off clears the spectrum ----
    api::set_fft(FftPatch { enabled: Some(false), ..fft_patch() }).await.expect("off");
    assert!(!fft().await.enabled && fft().await.available);
    assert_eq!(spectrum(), None);
    // ---- a channel off ends the FFT ----
    api::set_fft(FftPatch { enabled: Some(true), source: Some(1), ..fft_patch() }).await.expect("on, channel 1");
    api::set_trace(1, TracePatch { enabled: Some(false), ..TracePatch::default() }).await.expect("channel 1 off");
    let g = fft().await;
    assert!(g.available && !g.enabled && g.sources == vec![0], "{g:?}");
    expect_fft_rejected(FftPatch { source: Some(1), ..fft_patch() }, PxErrorCode::InvalidState).await;
    api::set_trace(1, TracePatch { enabled: Some(true), ..TracePatch::default() }).await.expect("channel 1 on");
    assert!(!fft().await.enabled, "the FFT stays off when the channel is back");
    api::start_capture(true).await.unwrap();
    api::wait_for_capture(TIMEOUT).await.unwrap();
}

/// The XY section of the test: state, round trip, rejections, the points and
/// their decimation. Runs in oscilloscope mode with both channels on and a
/// capture in the buffer.
async fn xy_section() {
    // ---- off, with the defaults ----
    let x = xy().await;
    assert!(x.available && !x.enabled, "{x:?}");
    assert_eq!((x.x, x.y, x.sources.clone()), (0, 1, vec![0, 1]));
    assert!(x.percent_min >= 1.0 && x.percent_min <= 100.0, "{x:?}");
    assert_eq!(x.percent, x.percent_min, "the slider starts at its minimum");
    assert_eq!(xy_points(1000), None, "no points while it is off");
    assert_eq!(xy_points(0), None, "no points for zero points");
    api::set_xy(xy_patch()).await.expect("an empty patch");
    assert_eq!(xy().await, x);
    // ---- on ----
    api::set_xy(XyPatch { enabled: Some(true), ..xy_patch() }).await.expect("xy on");
    let on = xy().await;
    assert!(on.enabled && (on.x, on.y, on.percent) == (0, 1, x.percent), "{on:?}");
    let all = xy_points(1 << 22).expect("points of the capture");
    assert!(all.points.len() > 100, "{}", all.points.len());
    let distinct: std::collections::HashSet<_> = all.points.iter().collect();
    assert!(distinct.len() > 10, "the demo's waves move: {} distinct points", distinct.len());
    // ---- decimation: at most max, evenly spaced from the first sample ----
    let few = xy_points(100).expect("decimated");
    assert!(!few.points.is_empty() && few.points.len() <= 100, "{}", few.points.len());
    assert!(few.points.len() >= 50, "an even stride keeps more than half the cap: {}", few.points.len());
    assert_eq!(few.points[0], all.points[0]);
    let step = all.points.len().div_ceil(100);
    assert!(few.points.iter().enumerate().all(|(i, p)| *p == all.points[i * step]), "evenly spaced by {step}");
    assert_eq!(xy_points(1).expect("one point").points, vec![all.points[0]]);
    // ---- axes swap ----
    api::set_xy(XyPatch { x: Some(1), y: Some(0), ..xy_patch() }).await.expect("swap the axes");
    let swapped = xy().await;
    assert!(swapped.enabled && (swapped.x, swapped.y) == (1, 0), "{swapped:?}");
    let sw = xy_points(1 << 22).expect("swapped points");
    assert_eq!(sw.points.len(), all.points.len());
    assert!(sw.points.iter().zip(&all.points).all(|(a, b)| (a.0, a.1) == (b.1, b.0)), "x and y trade places");
    // One channel on both axes plots the diagonal.
    api::set_xy(XyPatch { x: Some(0), y: Some(0), ..xy_patch() }).await.expect("same channel");
    assert!(xy_points(1000).expect("diagonal").points.iter().all(|p| p.0 == p.1));
    api::set_xy(XyPatch { x: Some(0), y: Some(1), ..xy_patch() }).await.unwrap();
    // ---- percent ----
    if x.percent_min < 100.0 {
        api::set_xy(XyPatch { percent: Some(100.0), ..xy_patch() }).await.expect("whole capture");
        let whole = xy_points(1 << 22).unwrap().points.len();
        api::set_xy(XyPatch { percent: Some(x.percent_min), ..xy_patch() }).await.expect("the minimum");
        assert_eq!(xy().await.percent, x.percent_min);
        let part = xy_points(1 << 22).unwrap().points.len();
        assert!(part < whole && part > 0, "{part} of {whole}");
        let expected = (whole as f64 * x.percent_min / 100.0) as usize;
        assert!(part.abs_diff(expected) <= 1, "{part} near {expected}");
    } else {
        api::set_xy(XyPatch { percent: Some(100.0), ..xy_patch() }).await.expect("100 is the only value");
        assert_eq!(xy().await.percent, 100.0);
    }
    // ---- rejections change nothing ----
    expect_xy_rejected(XyPatch { x: Some(7), ..xy_patch() }, PxErrorCode::ChannelNotFound).await;
    expect_xy_rejected(XyPatch { y: Some(-1), ..xy_patch() }, PxErrorCode::ChannelNotFound).await;
    expect_xy_rejected(XyPatch { percent: Some(101.0), ..xy_patch() }, PxErrorCode::InvalidRequest).await;
    expect_xy_rejected(XyPatch { percent: Some(0.0), ..xy_patch() }, PxErrorCode::InvalidRequest).await;
    expect_xy_rejected(XyPatch { percent: Some(99.5), ..xy_patch() }, PxErrorCode::InvalidRequest).await;
    expect_xy_rejected(XyPatch { percent: Some(-5.0), ..xy_patch() }, PxErrorCode::InvalidRequest).await;
    expect_xy_rejected(XyPatch { percent: Some(f64::NAN), ..xy_patch() }, PxErrorCode::InvalidRequest).await;
    if x.percent_min > 1.0 {
        expect_xy_rejected(XyPatch { percent: Some(x.percent_min - 1.0), ..xy_patch() }, PxErrorCode::InvalidRequest).await;
    }
    // One bad value stops the whole patch.
    expect_xy_rejected(XyPatch { x: Some(1), y: Some(7), enabled: Some(false), ..xy_patch() }, PxErrorCode::ChannelNotFound).await;
    expect_xy_rejected(XyPatch { y: Some(0), percent: Some(1000.0), ..xy_patch() }, PxErrorCode::InvalidRequest).await;
    assert!(xy_points(100).is_some(), "still plotting after the rejections");
    // ---- off keeps the setup ----
    api::set_xy(XyPatch { x: Some(1), y: Some(0), ..xy_patch() }).await.unwrap();
    api::set_xy(XyPatch { enabled: Some(false), ..xy_patch() }).await.expect("xy off");
    let off = xy().await;
    assert!(off.available && !off.enabled && (off.x, off.y) == (1, 0), "{off:?}");
    assert_eq!(xy_points(100), None);
    // A change while off stays off.
    api::set_xy(XyPatch { x: Some(0), y: Some(1), ..xy_patch() }).await.expect("axes while off");
    assert!(!xy().await.enabled);
    api::set_xy(XyPatch { enabled: Some(true), ..xy_patch() }).await.expect("on again");
    assert!(xy().await.enabled && xy_points(100).is_some());
    // ---- a channel off ends the plot ----
    api::set_trace(1, TracePatch { enabled: Some(false), ..TracePatch::default() }).await.expect("channel 1 off");
    let g = xy().await;
    assert!(!g.available && !g.enabled && g.sources == vec![0], "{g:?}");
    assert_eq!(xy_points(100), None);
    expect_xy_rejected(XyPatch { enabled: Some(true), ..xy_patch() }, PxErrorCode::InvalidState).await;
    api::set_trace(1, TracePatch { enabled: Some(true), ..TracePatch::default() }).await.expect("channel 1 on");
    let back = xy().await;
    assert!(back.available && !back.enabled, "the plot stays off when the channel is back: {back:?}");
    api::start_capture(true).await.unwrap();
    api::wait_for_capture(TIMEOUT).await.unwrap();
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

        // ---- the FFT ----
        fft_section().await;
        // ---- the XY plot ----
        xy_section().await;
        // ---- the mode ends math and the FFT ----
        api::set_fft(FftPatch { enabled: Some(true), length: Some(1024.0), ..fft_patch() }).await.expect("fft on");
        api::set_math(MathPatch { enabled: Some(true), ..patch() }).await.expect("math on");
        api::set_xy(XyPatch { enabled: Some(true), ..xy_patch() }).await.expect("xy on");
        assert!(state().await.math.enabled && fft().await.enabled && xy().await.enabled);
        api::set_work_mode(WorkMode::Logic).await.unwrap();
        let f = state().await;
        assert!(!f.math.available && !f.math.enabled, "{f:?}");
        assert!(!f.fft.available && !f.fft.enabled, "{f:?}");
        assert!(!f.xy.available && !f.xy.enabled, "{f:?}");
        assert_eq!(columns(), None);
        assert_eq!(spectrum(), None);
        assert_eq!(xy_points(100), None);
        expect_xy_rejected(XyPatch { enabled: Some(true), ..xy_patch() }, PxErrorCode::InvalidState).await;
        expect_rejected(MathPatch { enabled: Some(true), ..patch() }, PxErrorCode::InvalidState).await;
        expect_fft_rejected(FftPatch { enabled: Some(true), ..fft_patch() }, PxErrorCode::InvalidState).await;
    });
}
