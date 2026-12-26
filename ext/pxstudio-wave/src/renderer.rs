//! `pxstudio/waveform`: the [`GpuRenderer`] TSX mounts with `gpuView`.

use std::time::Instant;

use nsh_core::JsonValue;
use nsh_gpu::{GpuContext, GpuFrame, GpuRenderer};

use crate::{
    gpu::Gpu,
    props::{AnnMark, Color, Lane, Palette, PulseMark, View, lanes_from_json},
    scene::{self, Input, LaneCache},
    source::{CoreSource, RenderView, Source},
};

/// What the last frame cost, for the `frame` event (`stats` prop).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FrameStats {
    /// Building the scene: queries and geometry (ms).
    pub build_ms: f64,
    /// Uploading and encoding it (ms).
    pub encode_ms: f64,
    pub rects: usize,
    pub labels: usize,
}

/// The waveform renderer. Props (TSX):
///
/// - `session`: `Session.renderHandle` (one session per app for now).
/// - `layout`: the lanes, `[{ kind, y, height, channel?, decoder?, row?,
///   color? }]` in points ([`lanes_from_json`]).
/// - `palette`: the theme's waveform colors ([`Palette::from_json`]).
/// - `hoverX`, `hoverY`: the pointer's position in points, or `null`.
/// - `hoverMeasure`: on an analog or oscilloscope lane with a value axis, a
///   dashed line at the pointer, a point on the trace and its value (PXTOOL
///   `paint_hover_measure`). Off when left out.
/// - `annMark`: `{ decoder, start, end }`, the annotation the protocol list
///   selected: a triangle under its box; `null` for none.
/// - `ruler`: the ruler's height in points (24 when left out; 0: none).
/// - `scrollY`: how far the lanes are scrolled up, in points (0 when left
///   out); lanes draw below the ruler only.
/// - `view`: `"time"` (the default, lanes on the time axis), `"spectrum"`
///   (the FFT on its own frequency axis, `ruler` is the frequency ruler's
///   height) or `"xy"` (the Lissajous plot in a centred square).
/// - `traceColor`: the spectrum's and the XY plot's color (`#rrggbbaa`); the palette's
///   foreground when left out.
/// - `marker`: the search hit's sample, or `null`: a line and a ruler
///   triangle in the time view.
/// - `outOfRange`: the text of an analog lane's out-of-range label (empty:
///   none), already in the user's language. A lane's `axis` (`{ min, max }`
///   in volts at its bottom and top) gives it a value axis.
/// - `timeOrigin`: `"start"` (default) or `"trigger"`: the ruler counts from
///   sample 0 or from the trigger (negative before it, a `T` flag on the
///   trigger line). Without a trigger the ruler counts from the start.
/// - `pulse`: the hover pulse measure, `{ y, start, mid, end? }` (the logic
///   lane's middle in layout points, the edges in samples) or `null`: arrows
///   along the lane between the edges ([`PulseMark`]).
/// - `zoomHint`, `unshown`: what a decode row says when zoomed out past its
///   annotations and when its layer is hidden, in the user's language.
/// - `laneTint`: tint each trace's lanes with its color (a decode lane's
///   `slot` picks its decoder color); `midline`: a dotted line along each
///   logic lane's middle. Both off when left out.
/// - `viewMix`: the animated value an animated zoom moves
///   (`Session.viewMix()`).
/// - `stats`: emit a `frame` event with [`FrameStats`] after each frame.
///
/// The viewport and cursors are not props: the renderer reads them from
/// the core's mirror every frame (exact sample positions; NSH's animated
/// values are `f32`).
pub struct Waveform {
    source: Box<dyn Source>,
    lanes: Vec<Lane>,
    palette: Palette,
    hover_x: Option<f32>,
    hover_y: Option<f32>,
    hover_measure: bool,
    ann_mark: Option<AnnMark>,
    ruler: f32,
    scroll_y: f32,
    view_kind: View,
    trace_color: Option<Color>,
    marker: Option<f64>,
    out_of_range: String,
    from_trigger: bool,
    pulse: Option<PulseMark>,
    zoom_hint: String,
    unshown: String,
    lane_tint: bool,
    midline: bool,
    mix: f32,
    stats: bool,
    samplerate: f64,
    gpu: Option<Gpu>,
    cache: LaneCache,
    animating: bool,
    _wake: Option<Box<dyn Send>>,
    last: FrameStats,
}

impl Waveform {
    /// A renderer of the app's session.
    pub fn new() -> Self {
        Self::with_source(Box::new(CoreSource))
    }

    /// A renderer of `source` (the tests' synthetic data).
    pub fn with_source(source: Box<dyn Source>) -> Self {
        Waveform {
            source,
            lanes: Vec::new(),
            palette: Palette::default(),
            hover_x: None,
            hover_y: None,
            hover_measure: false,
            ann_mark: None,
            ruler: 24.0,
            scroll_y: 0.0,
            view_kind: View::Time,
            trace_color: None,
            marker: None,
            out_of_range: String::new(),
            from_trigger: false,
            pulse: None,
            zoom_hint: String::new(),
            unshown: String::new(),
            lane_tint: false,
            midline: false,
            mix: 1.0,
            stats: false,
            samplerate: 0.0,
            gpu: None,
            cache: LaneCache::default(),
            animating: false,
            _wake: None,
            last: FrameStats::default(),
        }
    }

    /// What the last frame cost.
    pub fn last_stats(&self) -> FrameStats {
        self.last
    }
}

impl Default for Waveform {
    fn default() -> Self {
        Self::new()
    }
}

impl GpuRenderer for Waveform {
    fn prepare(&mut self, cx: &GpuContext<'_>) {
        let waker = cx.waker();
        self._wake = Some(self.source.on_change(Box::new(move || waker.wake())));
    }

    fn set_prop(&mut self, name: &str, value: Option<&JsonValue>) {
        match name {
            "layout" => self.lanes = lanes_from_json(value),
            "palette" => self.palette = Palette::from_json(value),
            "hoverX" => self.hover_x = value.and_then(JsonValue::as_f64).map(|v| v as f32),
            "hoverY" => self.hover_y = value.and_then(JsonValue::as_f64).map(|v| v as f32),
            "hoverMeasure" => self.hover_measure = value.and_then(JsonValue::as_bool).unwrap_or(false),
            "annMark" => self.ann_mark = AnnMark::from_json(value),
            "ruler" => self.ruler = value.and_then(JsonValue::as_f64).map_or(24.0, |v| v.max(0.0) as f32),
            "scrollY" => self.scroll_y = value.and_then(JsonValue::as_f64).map_or(0.0, |v| v.max(0.0) as f32),
            "view" => self.view_kind = View::parse(value),
            "traceColor" => self.trace_color = value.and_then(JsonValue::as_str).and_then(Color::parse),
            "marker" => self.marker = value.and_then(JsonValue::as_f64).filter(|v| v.is_finite()),
            "outOfRange" => self.out_of_range = value.and_then(JsonValue::as_str).unwrap_or_default().to_string(),
            "timeOrigin" => self.from_trigger = value.and_then(JsonValue::as_str) == Some("trigger"),
            "pulse" => self.pulse = PulseMark::from_json(value),
            "zoomHint" => self.zoom_hint = value.and_then(JsonValue::as_str).unwrap_or_default().to_string(),
            "unshown" => self.unshown = value.and_then(JsonValue::as_str).unwrap_or_default().to_string(),
            "laneTint" => self.lane_tint = value.and_then(JsonValue::as_bool).unwrap_or(false),
            "midline" => self.midline = value.and_then(JsonValue::as_bool).unwrap_or(false),
            "viewMix" => self.mix = value.and_then(JsonValue::as_f64).map_or(1.0, |v| v as f32),
            "stats" => self.stats = value.and_then(JsonValue::as_bool).unwrap_or(false),
            _ => {}
        }
    }

    fn set_animated_number(&mut self, name: &str, value: f64) {
        if name == "viewMix" {
            self.mix = value as f32;
        } else {
            let json = serde_json::Number::from_f64(value).map_or(JsonValue::Null, JsonValue::Number);
            self.set_prop(name, Some(&json));
        }
    }

    fn animating(&self) -> bool {
        // A transition whose animated value stopped reaching the renderer
        // still finishes; a busy core gets another try next frame.
        self.animating
    }

    fn render(&mut self, frame: &mut GpuFrame<'_>) {
        let started = Instant::now();
        let (width, height, scale) = (frame.width(), frame.height(), frame.scale());
        let (view, transitioning) = self.source.displayed(self.mix).unwrap_or((RenderView::default(), false));
        if let Ok(rate) = self.source.samplerate() {
            self.samplerate = rate;
        }
        let input = Input {
            width,
            height,
            scale,
            view: &view,
            samplerate: self.samplerate,
            lanes: &self.lanes,
            palette: &self.palette,
            hover_x: self.hover_x,
            hover_y: self.hover_y,
            hover_measure: self.hover_measure,
            ann_mark: self.ann_mark.as_ref(),
            ruler: self.ruler,
            scroll_y: self.scroll_y,
            view_kind: self.view_kind,
            trace_color: self.trace_color,
            marker: self.marker,
            out_of_range: &self.out_of_range,
            from_trigger: self.from_trigger,
            pulse: self.pulse,
            zoom_hint: &self.zoom_hint,
            unshown: &self.unshown,
            lane_tint: self.lane_tint,
            midline: self.midline,
        };
        // The spectrum has its own axis: it needs no time view.
        let scene = if view.samples_per_point > 0.0 || self.view_kind != View::Time {
            scene::build(&input, &*self.source, &mut self.cache)
        } else {
            scene::Scene::default()
        };
        self.animating = transitioning || scene.busy;
        let built = Instant::now();

        let format = frame.format();
        if self.gpu.as_ref().is_none_or(|g| g.format() != format) {
            self.gpu = Some(Gpu::new(frame.device(), frame.queue(), format));
        }
        let gpu = self.gpu.as_mut().expect("made above");
        let target = frame.target().clone();
        let device = frame.device().clone();
        let queue = frame.queue().clone();
        gpu.draw(&device, &queue, frame.encoder(), &target, (width, height), self.palette.bg, &scene);

        self.last = FrameStats {
            build_ms: (built - started).as_secs_f64() * 1000.0,
            encode_ms: built.elapsed().as_secs_f64() * 1000.0,
            rects: scene.rects.len(),
            labels: scene.labels.len(),
        };
        if self.stats {
            frame.emit(
                "frame",
                serde_json::json!({
                    "buildMs": self.last.build_ms,
                    "encodeMs": self.last.encode_ms,
                    "rects": self.last.rects,
                    "labels": self.last.labels,
                }),
            );
        }
    }
}
