//! The GPU renderer's way into the core (design §4.1, §5.2): what
//! `ext/pxstudio-wave` reads on NSH's render thread, every frame, without
//! going through the core thread.
//!
//! # Locking
//!
//! - **Viewport mirror.** The core thread publishes the `ViewState` here
//!   whenever it changes (its `on_changed` hook calls
//!   [`core_view_published`]), so the renderer reads the current viewport
//!   and cursors from a Rust mutex held for a copy, never from pxcore.
//! - **Sample data.** [`logic_columns`] and [`decode_spans`] call into the
//!   bridge on the calling thread. The bridge's render lock is a
//!   `shared_mutex` the core thread holds exclusively while it dispatches
//!   any event (jobs, timers, queued calls), so traces, decoders and the
//!   view data only change while it is held. A query takes it shared with
//!   `try_lock`: when the core is busy the query returns [`Busy`] at once
//!   and the renderer keeps its last frame and asks for another. The render
//!   thread never waits for the core thread, and the core thread waits for
//!   at most one query (a query covers one channel or one decoder row).
//! - **Capture.** Acquisition threads never take the render lock. Appends
//!   use each snapshot's own mutex (a query holds it for one channel); the
//!   first payload of a capture, which reallocates a snapshot, and the swap
//!   of the view buffer take pxcore's `SigSession::view_data_lock()`
//!   exclusively, which queries hold shared for one channel.
//! - **Wake-ups.** Every core event that changes what is drawn (data, view,
//!   signals, decoders) bumps [`revision`] and wakes the registered
//!   renderers ([`add_waker`]), so they draw while a capture streams and
//!   rest otherwise.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};

use crate::{
    core::{CoreEvent, EventKind},
    ffi::ffi,
};

/// The core thread was dispatching; try again on a later frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Busy;

/// The viewport as the renderer draws it. Positions are in points (the
/// width TSX reports); samples are exact (`f64`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenderView {
    /// The width the view state was given, in points.
    pub width: f64,
    /// Samples per point.
    pub samples_per_point: f64,
    /// The sample at the left edge.
    pub offset_samples: f64,
    /// The time cursors: `(key, sample)`.
    pub cursors: Vec<(u64, u64)>,
    /// The Y (voltage) cursors: `(key, channel, volts)`.
    pub y_cursors: Vec<(u64, i32, f64)>,
    /// The trigger's sample.
    pub trigger: Option<u64>,
}

impl RenderView {
    /// The visible window.
    pub fn window(&self) -> Window {
        Window {
            offset_samples: self.offset_samples,
            samples_per_point: self.samples_per_point,
        }
    }
}

/// A horizontal viewport: the left edge and the zoom.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Window {
    pub offset_samples: f64,
    pub samples_per_point: f64,
}

impl Window {
    /// The window `t` (0..1) of the way from `self` to `to`: the zoom moves
    /// geometrically and the sample under the view's centre linearly, so a
    /// fit glides rather than swings.
    pub fn lerp(self, to: Window, t: f64, width: f64) -> Window {
        let t = t.clamp(0.0, 1.0);
        let (a, b) = (self.samples_per_point.max(1e-12), to.samples_per_point.max(1e-12));
        let spp = (a.ln() + (b.ln() - a.ln()) * t).exp();
        let half = width / 2.0;
        let (ca, cb) = (self.offset_samples + half * a, to.offset_samples + half * b);
        let centre = ca + (cb - ca) * t;
        Window { offset_samples: centre - half * spp, samples_per_point: spp }
    }
}

/// An animated change of the displayed window (zoom to fit), drawn while
/// the animated value bound to the renderer's `viewMix` prop moves toward
/// `toward` (0 or 1). The view state is already at `to`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transition {
    pub from: Window,
    pub to: Window,
    pub toward: f32,
    /// Since when, so a renderer never stays on `from` if its animated value
    /// stops reaching it.
    pub started: std::time::Instant,
}

impl Transition {
    /// How far along it is for `mix`, the bound value now (0..1).
    pub fn progress(&self, mix: f32) -> f64 {
        let p = if self.toward >= 0.5 { mix } else { 1.0 - mix };
        p.clamp(0.0, 1.0) as f64
    }
}

#[derive(Default)]
struct TransitionState {
    /// A fit is being computed: keep showing this until it is known.
    pending: Option<Window>,
    active: Option<Transition>,
    /// The value the animated value rests at after the last transition.
    rest: f32,
}

static VIEW: Mutex<Option<RenderView>> = Mutex::new(None);
static TRANSITION: Mutex<TransitionState> =
    Mutex::new(TransitionState { pending: None, active: None, rest: 1.0 });
static REVISION: AtomicU64 = AtomicU64::new(1);

type Waker = Arc<dyn Fn() + Send + Sync>;
static WAKERS: Mutex<Vec<(u64, Waker)>> = Mutex::new(Vec::new());
static NEXT_WAKER: AtomicU64 = AtomicU64::new(1);

/// The viewport the core has now (`None` until the core has started).
pub fn view() -> Option<RenderView> {
    let mut view = VIEW.lock().unwrap().clone()?;
    // The Y cursors are Rust's own (`crate::ycursor`), read when asked for.
    view.y_cursors = crate::ycursor::list().into_iter().map(|c| (c.key, c.channel, c.volts)).collect();
    Some(view)
}

/// What to draw now: the view state, or the window a transition shows for
/// `mix` (the renderer's bound `viewMix`).
pub fn displayed(mix: f32) -> Option<(RenderView, bool)> {
    let mut view = view()?;
    let t = TRANSITION.lock().unwrap();
    if let Some(from) = t.pending {
        view.offset_samples = from.offset_samples;
        view.samples_per_point = from.samples_per_point;
        return Some((view, true));
    }
    if let Some(tr) = t.active {
        let p = tr.progress(mix);
        let timed_out = tr.started.elapsed().as_millis() > 1000;
        if p < 1.0 && !timed_out {
            let w = tr.from.lerp(tr.to, p, view.width);
            view.offset_samples = w.offset_samples;
            view.samples_per_point = w.samples_per_point;
            return Some((view, true));
        }
    }
    Some((view, false))
}

/// Changes on every core event that changes what is drawn.
pub fn revision() -> u64 {
    REVISION.load(Ordering::Acquire)
}

/// Removes its waker when dropped.
pub struct WakerHandle(u64);

impl Drop for WakerHandle {
    fn drop(&mut self) {
        WAKERS.lock().unwrap().retain(|(id, _)| *id != self.0);
    }
}

/// Calls `wake` (from any thread) whenever what is drawn changes.
pub fn add_waker(wake: impl Fn() + Send + Sync + 'static) -> WakerHandle {
    let id = NEXT_WAKER.fetch_add(1, Ordering::Relaxed);
    WAKERS.lock().unwrap().push((id, Arc::new(wake)));
    WakerHandle(id)
}

pub(crate) fn changed() {
    REVISION.fetch_add(1, Ordering::AcqRel);
    let wakers: Vec<Waker> = WAKERS.lock().unwrap().iter().map(|(_, w)| w.clone()).collect();
    for wake in wakers {
        wake();
    }
}

/// The view state changed (core thread, from C++).
pub(crate) fn core_view_published(v: ffi::ViewRaw) {
    let view = RenderView {
        width: v.width as f64,
        samples_per_point: v.samples_per_pixel,
        offset_samples: v.offset_samples,
        cursors: v.cursors.iter().map(|c| (c.key, c.sample)).collect(),
        y_cursors: Vec::new(),
        trigger: (v.trig_index > 0).then_some(v.trig_index as u64),
    };
    {
        let mut t = TRANSITION.lock().unwrap();
        // A change made while no fit is pending ends any transition: the
        // pointer moved the view, so the view jumps to where it is.
        if t.pending.is_none() {
            t.active = None;
        }
    }
    *VIEW.lock().unwrap() = Some(view);
    changed();
}

/// A core event (any thread).
pub(crate) fn core_event(event: &CoreEvent) {
    // A device, mode or capture change ends the Y cursors (the pump reads
    // the view after this, so its state is already without them).
    if event.kind == EventKind::CoreMessage && crate::ycursor::clears_on_message(event.code) {
        crate::ycursor::clear();
    }
    // The signal list changed (a mode, a channel on or off): cursors on
    // channels that are gone go too.
    if event.kind == EventKind::SignalsChanged {
        crate::ycursor::prune_later();
    }
    match event.kind {
        EventKind::DataUpdated
        | EventKind::CoreMessage
        | EventKind::SignalsChanged
        | EventKind::DecodeDone
        | EventKind::FrameEnded
        | EventKind::TriggerReceived
        | EventKind::FunctionsChanged => changed(),
        _ => {}
    }
}

/// Starts holding the displayed window where it is, before a change that
/// will animate (core thread, before the change).
pub(crate) fn hold_for_transition() {
    let from = view().map(|v| v.window());
    let mut t = TRANSITION.lock().unwrap();
    // Mid-transition, start from what is on screen.
    t.pending = from;
}

/// Ends the hold: animates from the held window to the view state. The
/// value the animated value must move to; `None` when nothing changed.
pub(crate) fn begin_transition() -> Option<f32> {
    let to = view().map(|v| v.window());
    let mut t = TRANSITION.lock().unwrap();
    let from = t.pending.take()?;
    let to = to?;
    if from == to {
        t.active = None;
        drop(t);
        changed();
        return None;
    }
    let toward = if t.rest >= 0.5 { 0.0 } else { 1.0 };
    t.rest = toward;
    t.active = Some(Transition { from, to, toward, started: std::time::Instant::now() });
    drop(t);
    changed();
    Some(toward)
}

/// The current transition, if one is drawing.
pub fn transition() -> Option<Transition> {
    TRANSITION.lock().unwrap().active
}

/// What the view data holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DataInfo {
    pub logic_samples: u64,
    pub samplerate: f64,
}

pub fn data_info() -> Result<DataInfo, Busy> {
    let r = ffi::render_data_info();
    if r.status == 1 {
        return Err(Busy);
    }
    Ok(DataInfo { logic_samples: r.logic_samples, samplerate: r.samplerate })
}

/// Bits of a [`LogicColumns`] column.
pub mod column {
    /// The level at the column's end.
    pub const LEVEL: u8 = 1;
    /// An edge inside the column.
    pub const EDGE: u8 = 2;
    /// The column has data.
    pub const DATA: u8 = 4;
}

/// A logic channel, one byte per column ([`column`] bits).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LogicColumns {
    /// The level at the first sample shown.
    pub first_level: bool,
    /// Samples in the view data.
    pub sample_count: u64,
    pub columns: Vec<u8>,
}

/// Logic channel `channel` over `columns` columns of `samples_per_column`
/// samples each, the first starting at sample `start` (may be negative:
/// columns before sample 0 have no data). `Ok(None)`: no data for it.
pub fn logic_columns(
    channel: i32,
    start: f64,
    samples_per_column: f64,
    columns: u32,
) -> Result<Option<LogicColumns>, Busy> {
    let r = ffi::render_logic_columns(channel, start, samples_per_column, columns.min(65535));
    match r.status {
        1 => Err(Busy),
        0 => Ok(Some(LogicColumns { first_level: r.first_level, sample_count: r.sample_count, columns: r.columns })),
        _ => Ok(None),
    }
}

/// An analog or DSO channel per column: the lowest and highest value in
/// each, as fractions of the channel's range (0: bottom). NaN: no data.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AnalogColumns {
    pub sample_count: u64,
    pub min: Vec<f32>,
    pub max: Vec<f32>,
}

/// Analog (or DSO) channel `channel` over the columns, as
/// [`logic_columns`]. A column reads at most 256 evenly spaced samples, so
/// a very wide column's extremes are approximate. `Ok(None)`: no data.
pub fn analog_columns(
    channel: i32,
    start: f64,
    samples_per_column: f64,
    columns: u32,
) -> Result<Option<AnalogColumns>, Busy> {
    let r = ffi::render_analog_columns(channel, start, samples_per_column, columns.min(65535));
    match r.status {
        1 => Err(Busy),
        0 => Ok(Some(AnalogColumns { sample_count: r.sample_count, min: r.min, max: r.max })),
        _ => Ok(None),
    }
}

/// The math channel per column: the lowest and highest value in each as
/// fractions of the lane (0: bottom), `zero` the zero line's fraction. NaN:
/// no data.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MathColumns {
    pub sample_count: u64,
    pub zero: f32,
    pub min: Vec<f32>,
    pub max: Vec<f32>,
}

/// The math channel over the columns, as [`analog_columns`]. `Ok(None)`:
/// math is off or has no data yet.
pub fn math_columns(start: f64, samples_per_column: f64, columns: u32) -> Result<Option<MathColumns>, Busy> {
    let r = ffi::render_math_columns(start, samples_per_column, columns.min(65535));
    match r.status {
        1 => Err(Busy),
        0 => Ok(Some(MathColumns { sample_count: r.sample_count, zero: r.zero, min: r.min, max: r.max })),
        _ => Ok(None),
    }
}

/// The FFT spectrum per column: the lowest and highest bin magnitude in each
/// (volts, linear), NaN where a column has no bin, plus what maps them to the
/// picture and the frequency axis.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpectrumColumns {
    pub min: Vec<f32>,
    pub max: Vec<f32>,
    /// Full scale of the linear axis, in volts.
    pub vmax: f64,
    /// 0 linear, 1 dBV.
    pub y_mode: i32,
    pub dbv_range: i32,
    pub nyquist_hz: f64,
    pub bin_hz: f64,
    /// The visible fraction of the spectrum and its left edge.
    pub scale: f64,
    pub offset: f64,
    pub dc_ignored: bool,
    /// The first visible bin (fractional) and the bins one column spans.
    pub first_bin: f64,
    pub bins_per_column: f64,
}

/// The enabled FFT over `columns` columns. `Ok(None)`: the FFT is off or has
/// no spectrum yet.
pub fn spectrum(columns: u32) -> Result<Option<SpectrumColumns>, Busy> {
    let r = ffi::render_spectrum(columns.min(65535));
    match r.status {
        1 => Err(Busy),
        0 => Ok(Some(SpectrumColumns {
            min: r.min,
            max: r.max,
            vmax: r.vmax,
            y_mode: r.y_mode,
            dbv_range: r.dbv_range,
            nyquist_hz: r.nyquist_hz,
            bin_hz: r.bin_hz,
            scale: r.scale,
            offset: r.offset,
            dc_ignored: r.dc_ignored,
            first_bin: r.first_bin,
            bins_per_column: r.bins_per_column,
        })),
        _ => Ok(None),
    }
}

/// The XY plot's points: `x, y` sample bytes (0 to 255), evenly decimated.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct XyPoints {
    pub points: Vec<(u8, u8)>,
}

/// At most `max_points` points of the enabled XY plot. `Ok(None)`: the plot is
/// off or the capture has no data of both channels.
pub fn xy_points(max_points: u32) -> Result<Option<XyPoints>, Busy> {
    let r = ffi::render_xy_points(max_points);
    match r.status {
        1 => Err(Busy),
        0 => Ok(Some(XyPoints { points: r.points.chunks_exact(2).map(|p| (p[0], p[1])).collect() })),
        _ => Ok(None),
    }
}

/// An annotation, or a run narrower than a column (`dense`).
#[derive(Debug, Clone, PartialEq)]
pub struct AnnSpan {
    pub start: u64,
    pub end: u64,
    pub class: i32,
    pub dense: bool,
    /// Long to short.
    pub texts: Vec<String>,
}

/// A decoder lane's spans over the view, and what the renderer needs to
/// draw them as PXTOOL does (DecodeTrace::paint_mid).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AnnSpans {
    pub spans: Vec<AnnSpan>,
    /// The row's shortest annotation (instants not counted) and its longest,
    /// in samples: PXTOOL shows "Zoom in for details" from them.
    pub min_len: u64,
    pub max_len: u64,
    /// The logic channels the decoder stack reads, each with the decoder's
    /// channel type (`srd_channel.type`), for the marks drawn on them.
    pub probes: Vec<(i32, i32)>,
}

/// Decoder `instance_id`'s lane `row` (`DecoderState.lanes[].index`) over
/// the columns, at most `max` spans. `Ok(None)`: no such decoder or lane, or
/// the lane or its layer is hidden.
pub fn decode_spans(
    instance_id: &str,
    row: i32,
    start: f64,
    samples_per_column: f64,
    columns: u32,
    max: u32,
) -> Result<Option<AnnSpans>, Busy> {
    let r = ffi::render_decode_spans(instance_id, row, start, samples_per_column, columns, max);
    match r.status {
        1 => Err(Busy),
        0 => Ok(Some(AnnSpans {
            spans: r
                .spans
                .into_iter()
                .map(|s| AnnSpan {
                    start: s.start,
                    end: s.end,
                    class: s.ann_class,
                    dense: s.dense,
                    texts: s.texts.into_iter().collect(),
                })
                .collect(),
            min_len: r.min_len,
            max_len: r.max_len,
            probes: r.probes.into_iter().map(|p| (p.channel, p.kind)).collect(),
        })),
        _ => Ok(None),
    }
}
