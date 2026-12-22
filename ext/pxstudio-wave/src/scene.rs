//! A frame as geometry: rectangles (one instanced draw) and text labels,
//! in physical pixels. Pure: what [`build`] makes depends only on its input
//! and the source's answers, so the pixel tests check it through the GPU.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};

use crate::{
    axis,
    props::{Color, Lane, LaneKind, Palette, View},
    ruler,
    source::{RenderView, Source, column},
};

/// One instance of the quad pipeline.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Rect {
    /// x, y, width, height in pixels.
    pub rect: [f32; 4],
    /// Premultiplied sRGB.
    pub color: [f32; 4],
}

/// How a label sits on its `x`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    /// `x` is the right edge.
    Right,
}

/// A line of text.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub text: String,
    /// Left edge (or centre) and top, in pixels.
    pub x: f32,
    pub y: f32,
    pub align: Align,
    /// Font size in pixels.
    pub size: f32,
    pub color: Color,
    /// Clip: the label never draws outside `[clip_left, clip_right)`.
    pub clip_left: f32,
    pub clip_right: f32,
}

/// What a frame draws.
#[derive(Debug, Default)]
pub struct Scene {
    pub rects: Vec<Rect>,
    pub labels: Vec<Label>,
    /// A query found the core busy: the lane kept its last geometry, and
    /// another frame should follow.
    pub busy: bool,
}

/// What [`build`] draws from.
pub struct Input<'a> {
    pub width: u32,
    pub height: u32,
    /// Pixels per point.
    pub scale: f32,
    pub view: &'a RenderView,
    pub samplerate: f64,
    pub lanes: &'a [Lane],
    pub palette: &'a Palette,
    /// Pointer position (points), when over the view.
    pub hover_x: Option<f32>,
    /// The ruler's height (points; 0: no ruler).
    pub ruler: f32,
    /// How far the lanes are scrolled up (points). Lanes draw below the
    /// ruler only; the cache keeps their unscrolled geometry.
    pub scroll_y: f32,
    /// What the whole view draws; `lanes` are for [`View::Time`].
    pub view_kind: View,
    /// The spectrum's trace color (from the trace data); `None`: the
    /// palette's foreground.
    pub trace_color: Option<Color>,
    /// The search hit to mark (a sample), when there is one.
    pub marker: Option<f64>,
    /// The text of an analog lane's out-of-range label (empty: none).
    pub out_of_range: &'a str,
    /// The ruler counts from the trigger sample instead of sample 0 (needs a trigger).
    pub from_trigger: bool,
}

/// A lane's last geometry, for frames when the core is busy.
#[derive(Default)]
pub struct LaneCache {
    lanes: HashMap<String, (Vec<Rect>, Vec<Label>)>,
    /// The spectrum's last answer (and the columns it was for).
    pub(crate) spectrum: Option<(u32, crate::source::SpectrumColumns)>,
    /// The XY plot's last points.
    pub(crate) xy: Option<crate::source::XyPoints>,
}

/// Text size (points) of the ruler and annotations.
pub const TEXT_POINTS: f32 = 11.0;
/// How opaque the search hit's line is (the cursor color, tinted).
const MARKER_ALPHA: f32 = 0.6;
/// Rows of the search hit's triangle in the ruler (its base is the widest).
const MARKER_ROWS: u32 = 6;
/// Most spans a decode lane asks for per frame.
const MAX_SPANS: u32 = 4096;

pub(crate) fn push(rects: &mut Vec<Rect>, x: f32, y: f32, w: f32, h: f32, color: Color) {
    if w > 0.0 && h > 0.0 && color.0[3] > 0.0 {
        rects.push(Rect { rect: [x, y, w, h], color: color.0 });
    }
}

/// `r` cut to the rows `[min, max)`; `None` when nothing is left.
fn clip_rect(mut r: Rect, min: f32, max: f32) -> Option<Rect> {
    let y0 = r.rect[1].max(min);
    let y1 = (r.rect[1] + r.rect[3]).min(max);
    if y1 <= y0 || r.color[3] <= 0.0 {
        return None;
    }
    r.rect[1] = y0;
    r.rect[3] = y1 - y0;
    Some(r)
}

/// Builds the frame.
pub fn build(input: &Input<'_>, source: &dyn Source, cache: &mut LaneCache) -> Scene {
    match input.view_kind {
        View::Time => {}
        View::Spectrum => return crate::spectrum::build(input, source, cache),
        View::Xy => return crate::xy::build(input, source, cache),
    }
    let mut scene = Scene::default();
    let s = input.scale.max(0.01);
    let (w, h) = (input.width as f32, input.height as f32);
    let line = s.round().max(1.0);
    let ruler = (input.ruler * s).round();
    let view = input.view;
    let spp = view.samples_per_point.max(1e-12);
    // Samples per pixel column.
    let spc = spp / s as f64;
    let p = input.palette;

    // ---- grid and ruler ----
    if input.samplerate > 0.0 {
        let spt = spp / input.samplerate; // seconds per point
        let step = ruler::major_step(spt);
        // The time of the ruler's origin: sample 0, or the trigger.
        let origin_s = match (input.from_trigger, view.trigger) {
            (true, Some(t)) => t as f64 / input.samplerate,
            _ => 0.0,
        };
        let offset_s = view.offset_samples / input.samplerate - origin_s;
        let width_pt = (w / s) as f64;
        for (t, x_pt) in ruler::major_ticks(offset_s, spt, width_pt, step) {
            let x = (x_pt as f32 * s).round();
            if x < -1.0 || x > w {
                continue;
            }
            push(&mut scene.rects, x, ruler, line, h - ruler, p.grid);
            if ruler > 0.0 {
                push(&mut scene.rects, x, ruler - 6.0 * s, line, 6.0 * s, p.fg);
                for m in 1..ruler::MINORS {
                    let xm = ((x_pt + m as f64 * step / spt / ruler::MINORS as f64) as f32 * s).round();
                    push(&mut scene.rects, xm, ruler - 3.0 * s, line, 3.0 * s, p.fg.alpha(0.6));
                }
                scene.labels.push(Label {
                    text: ruler::format_time(t, step),
                    x: x + 3.0 * s,
                    y: (2.0 * s).round(),
                    align: Align::Left,
                    size: TEXT_POINTS * s,
                    color: p.fg,
                    clip_left: 0.0,
                    clip_right: w,
                });
            }
        }
    }
    if ruler > 0.0 {
        push(&mut scene.rects, 0.0, ruler - line, w, line, p.grid);
    }

    // ---- lanes ----
    let scroll = (input.scroll_y.max(0.0) * s).round();
    for lane in input.lanes {
        let top = (lane.y * s).round();
        let bottom = ((lane.y + lane.height) * s).round();
        if bottom - scroll <= ruler || top - scroll >= h {
            continue;
        }
        let key = format!("{:?}@{}", lane.kind, lane.y);
        let mut rects = Vec::new();
        let mut labels = Vec::new();
        let ok = match &lane.kind {
            LaneKind::Logic { channel } => logic_lane(
                source,
                *channel,
                view.offset_samples,
                spc,
                input.width,
                top,
                bottom,
                line,
                lane.color.unwrap_or(p.fg),
                &mut rects,
            ),
            LaneKind::Decode { decoder, row } => decode_lane(
                source,
                decoder,
                *row,
                view.offset_samples,
                spc,
                input.width,
                top,
                bottom,
                line,
                s,
                p,
                &mut rects,
                &mut labels,
            ),
            LaneKind::Math => math_lane(
                source,
                view.offset_samples,
                spc,
                input.width,
                top,
                bottom,
                line,
                lane.color.unwrap_or(p.fg),
                &mut rects,
            ),
            LaneKind::Analog { channel, .. } => analog_lane(
                source,
                *channel,
                view.offset_samples,
                spc,
                input.width,
                top,
                bottom,
                line,
                lane.color.unwrap_or(p.fg),
                &mut rects,
                &mut labels,
                &AxisStyle { axis: lane.axis, out_of_range: input.out_of_range, scale: s, palette: p },
            ),
        };
        if ok {
            cache.lanes.insert(key, (rects.clone(), labels.clone()));
        } else {
            scene.busy = true;
            if let Some((r, l)) = cache.lanes.get(&key) {
                rects = r.clone();
                labels = l.clone();
            }
        }
        // The Y cursors on this lane: drawn after the cache, so they follow the
        // cursors at once and never go stale with a busy frame.
        if let (LaneKind::Analog { channel, .. }, Some(axis)) = (&lane.kind, lane.axis) {
            for (i, &(_, ch, volts)) in view.y_cursors.iter().enumerate() {
                if ch == *channel {
                    y_cursor(&mut rects, &mut labels, (top, bottom), axis, volts, i + 1, (w, line, s), p);
                }
            }
        }
        // Scroll, then keep only what is below the ruler and inside the view.
        let mut edge = vec![Rect { rect: [0.0, bottom - line, w, line], color: p.grid.alpha(0.5).0 }];
        for r in rects.iter_mut().chain(edge.iter_mut()) {
            r.rect[1] -= scroll;
        }
        scene.rects.extend(rects.into_iter().chain(edge).filter_map(|r| clip_rect(r, ruler, h)));
        scene.labels.extend(labels.into_iter().filter_map(|mut l| {
            l.y -= scroll;
            (l.y >= ruler && l.y + l.size <= h).then_some(l)
        }));
    }

    // ---- markers ----
    let x_of = |sample: f64| (((sample - view.offset_samples) / spp) as f32 * s).round();
    if let Some(t) = view.trigger {
        let x = x_of(t as f64);
        push(&mut scene.rects, x, ruler, line, h - ruler, p.trigger);
        // The time origin's flag: "T" at the trigger line when the ruler counts from it.
        if input.from_trigger && ruler > 0.0 && x >= -20.0 * s && x <= w + 20.0 * s {
            let fw = (16.0 * s).round();
            let fh = (14.0 * s).round();
            push(&mut scene.rects, x - (fw / 2.0).floor(), ruler - fh, fw, fh, p.trigger);
            scene.labels.push(Label {
                text: "T".into(),
                x: x + line / 2.0,
                y: ruler - fh + (1.0 * s).round(),
                align: Align::Center,
                size: TEXT_POINTS * s,
                color: p.bg,
                clip_left: 0.0,
                clip_right: w,
            });
        }
    }
    for (i, &(_, sample)) in view.cursors.iter().enumerate() {
        let x = x_of(sample as f64);
        if x < -20.0 * s || x > w + 20.0 * s {
            continue;
        }
        push(&mut scene.rects, x, ruler, line, h - ruler, p.cursor);
        if ruler > 0.0 {
            let fw = (16.0 * s).round();
            let fh = (14.0 * s).round();
            push(&mut scene.rects, x - (fw / 2.0).floor(), ruler - fh, fw, fh, p.cursor);
            scene.labels.push(Label {
                text: (i + 1).to_string(),
                x: x + line / 2.0,
                y: ruler - fh + (1.0 * s).round(),
                align: Align::Center,
                size: TEXT_POINTS * s,
                color: p.bg,
                clip_left: 0.0,
                clip_right: w,
            });
        }
    }
    // The search hit: a line like the cursors' (in a tint of their color, no
    // flag) and a small triangle in the ruler pointing at it.
    if let Some(sample) = input.marker {
        let x = x_of(sample);
        if x >= -line && x <= w + line {
            push(&mut scene.rects, x, ruler, line, h - ruler, p.cursor.alpha(MARKER_ALPHA));
            if ruler > 0.0 {
                let rows = MARKER_ROWS;
                for i in 0..rows {
                    let half = (rows - 1 - i) as f32 * line;
                    push(&mut scene.rects, x - half, ruler - (rows - i) as f32 * line, 2.0 * half + line, line, p.cursor);
                }
            }
        }
    }
    if let Some(hx) = input.hover_x {
        let x = (hx * s).round();
        push(&mut scene.rects, x, ruler, line, h - ruler, p.fg.alpha(0.35));
    }
    scene
}

/// A Y (voltage) cursor on an analog lane: a dashed line at its level across
/// the lane, in the cursor color, and a flag at the right edge with its number
/// and value. The level maps as the trace does (the lane less a 10% pad, the
/// `axis` from the bottom to the top); one outside the axis is not drawn.
#[allow(clippy::too_many_arguments)]
fn y_cursor(
    rects: &mut Vec<Rect>,
    labels: &mut Vec<Label>,
    (top, bottom): (f32, f32),
    (vmin, vmax): (f64, f64),
    volts: f64,
    number: usize,
    (w, line, s): (f32, f32, f32),
    p: &Palette,
) {
    let frac = ((volts - vmin) / (vmax - vmin)) as f32;
    if !(0.0..=1.0).contains(&frac) {
        return;
    }
    let pad = ((bottom - top) * 0.1).round().max(line);
    let (hi, lo) = (top + pad, bottom - pad - line);
    let y = (lo - frac * (lo - hi)).round();
    // The flag: "Y1 1.25 V" on a box of the cursor color, kept inside the lane.
    let text = format!("Y{number} {}", axis::format_level(volts));
    let size = TEXT_POINTS * s;
    let fw = (text.chars().count() as f32 * size * 0.6 + 8.0 * s).round();
    let fh = (14.0 * s).round();
    let fy = (y + (line / 2.0).floor() - (fh / 2.0).floor()).clamp(top, (bottom - fh).max(top));
    let fx = (w - fw).max(0.0);
    // The line, in dashes of four line widths with three between, up to the flag.
    let (dash, gap) = (4.0 * line, 3.0 * line);
    let mut x = 0.0;
    while x < fx {
        push(rects, x, y, dash.min(fx - x), line, p.cursor);
        x += dash + gap;
    }
    push(rects, fx, fy, w - fx, fh, p.cursor);
    labels.push(Label {
        text,
        x: fx + fw / 2.0,
        y: fy + (1.0 * s).round(),
        align: Align::Center,
        size,
        color: p.bg,
        clip_left: fx,
        clip_right: w,
    });
}

/// A logic channel: a horizontal run at the high or low level between
/// edges, and a vertical line in each column with an edge. False when the
/// core was busy.
#[allow(clippy::too_many_arguments)]
fn logic_lane(
    source: &dyn Source,
    channel: i32,
    start: f64,
    spc: f64,
    columns: u32,
    top: f32,
    bottom: f32,
    line: f32,
    color: Color,
    rects: &mut Vec<Rect>,
) -> bool {
    let cols = match source.logic_columns(channel, start, spc, columns) {
        Ok(Some(c)) => c,
        Ok(None) => return true,
        Err(_) => return false,
    };
    let pad = ((bottom - top) * 0.2).round().max(line);
    let high = top + pad;
    let low = bottom - pad - line;
    let level_y = |level: bool| if level { high } else { low };
    let mut level = cols.first_level;
    let mut run: Option<usize> = None;
    for (i, &c) in cols.columns.iter().enumerate() {
        if c & column::DATA == 0 {
            if let Some(a) = run.take() {
                push(rects, a as f32, level_y(level), (i - a) as f32, line, color);
            }
            continue;
        }
        let a = *run.get_or_insert(i);
        if c & column::EDGE != 0 {
            if i > a {
                push(rects, a as f32, level_y(level), (i - a) as f32, line, color);
            }
            push(rects, i as f32, high, line, low - high + line, color);
            run = Some(i);
        }
        level = c & column::LEVEL != 0;
    }
    if let Some(a) = run {
        push(rects, a as f32, level_y(level), (cols.columns.len() - a) as f32, line, color);
    }
    true
}

/// What an analog lane draws besides its trace.
struct AxisStyle<'a> {
    /// The values at the lane's bottom and top (volts).
    axis: Option<(f64, f64)>,
    /// The out-of-range label's text (empty: none).
    out_of_range: &'a str,
    scale: f32,
    palette: &'a Palette,
}

/// An analog or DSO channel: per column, a vertical bar from its lowest to
/// its highest value (a min/max envelope; at high zoom, the trace itself).
/// The channel's whole range spans the lane's height less a 10% pad, so
/// the vertical scale is a fraction of the view's height, not volts. False
/// when the core was busy. With an `axis` the lane gets tick labels at its
/// left edge; when a column reaches the end of the range the lane says so
/// (`out_of_range`) at its top right.
#[allow(clippy::too_many_arguments)]
fn analog_lane(
    source: &dyn Source,
    channel: i32,
    start: f64,
    spc: f64,
    columns: u32,
    top: f32,
    bottom: f32,
    line: f32,
    color: Color,
    rects: &mut Vec<Rect>,
    labels: &mut Vec<Label>,
    style: &AxisStyle<'_>,
) -> bool {
    let cols = match source.analog_columns(channel, start, spc, columns) {
        Ok(Some(c)) => c,
        Ok(None) => return true,
        Err(_) => return false,
    };
    let pad = ((bottom - top) * 0.1).round().max(line);
    let (hi, lo) = (top + pad, bottom - pad - line);
    let y = |v: f32| (lo - v.clamp(0.0, 1.0) * (lo - hi)).round();
    for (i, (&min, &max)) in cols.min.iter().zip(&cols.max).enumerate() {
        if min.is_nan() || max.is_nan() {
            continue;
        }
        let (a, b) = (y(max), y(min));
        push(rects, i as f32, a, line, b - a + line, color);
    }
    let (s, p) = (style.scale, style.palette);
    let size = TEXT_POINTS * s;
    let w = columns as f32;
    if let Some((vmin, vmax)) = style.axis {
        // About one tick for each 36 points of the lane.
        let count = (((bottom - top) / s / 36.0).floor() as usize).max(2);
        let (values, step) = axis::ticks(vmin, vmax, count);
        for v in values {
            let frac = ((v - vmin) / (vmax - vmin)) as f32;
            let ty = y(frac);
            // The label sits on the tick; one that would leave the lane is left out.
            let label_y = (ty - size * 0.62).round();
            if label_y < top || label_y + size > bottom {
                continue;
            }
            push(rects, 0.0, ty, (4.0 * s).round(), line, p.fg.alpha(0.6));
            labels.push(Label {
                text: axis::format_volts(v, step),
                x: (6.0 * s).round(),
                y: label_y,
                align: Align::Left,
                size,
                color: p.fg,
                clip_left: 0.0,
                clip_right: w,
            });
        }
    }
    // Out of range: a column reaches either end of the channel's range.
    let clipped = cols.min.iter().zip(&cols.max).any(|(&lo, &hi)| (!lo.is_nan() && lo <= 0.0) || (!hi.is_nan() && hi >= 1.0));
    if clipped && !style.out_of_range.is_empty() {
        labels.push(Label {
            text: style.out_of_range.to_string(),
            x: w - (6.0 * s).round(),
            y: (top + 2.0 * s).round(),
            align: Align::Right,
            size,
            color: p.trigger,
            clip_left: 0.0,
            clip_right: w,
        });
    }
    true
}

/// The math channel: the envelope of an analog lane, in the same lane
/// fractions (a 10% pad, the zero line at the core's `zero`), plus a dotted
/// zero line. False when the core was busy.
#[allow(clippy::too_many_arguments)]
fn math_lane(
    source: &dyn Source,
    start: f64,
    spc: f64,
    columns: u32,
    top: f32,
    bottom: f32,
    line: f32,
    color: Color,
    rects: &mut Vec<Rect>,
) -> bool {
    let cols = match source.math_columns(start, spc, columns) {
        Ok(Some(c)) => c,
        Ok(None) => return true,
        Err(_) => return false,
    };
    let pad = ((bottom - top) * 0.1).round().max(line);
    let (hi, lo) = (top + pad, bottom - pad - line);
    let y = |v: f32| (lo - v.clamp(0.0, 1.0) * (lo - hi)).round();
    // The zero line: dashes of four line widths, four apart.
    let zero = y(cols.zero);
    let (dash, gap) = (4.0 * line, 4.0 * line);
    let mut x = 0.0;
    while x < columns as f32 {
        push(rects, x, zero, dash.min(columns as f32 - x), line, color.alpha(0.5));
        x += dash + gap;
    }
    for (i, (&min, &max)) in cols.min.iter().zip(&cols.max).enumerate() {
        if min.is_nan() || max.is_nan() {
            continue;
        }
        let (a, b) = (y(max), y(min));
        push(rects, i as f32, a, line, b - a + line, color);
    }
    true
}
/// A decoder row: a box per annotation with the longest of its texts that
/// fits, and a solid band where annotations are narrower than a column.
#[allow(clippy::too_many_arguments)]
fn decode_lane(
    source: &dyn Source,
    decoder: &str,
    row: i32,
    start: f64,
    spc: f64,
    columns: u32,
    top: f32,
    bottom: f32,
    line: f32,
    scale: f32,
    p: &Palette,
    rects: &mut Vec<Rect>,
    labels: &mut Vec<Label>,
) -> bool {
    let spans = match source.decode_spans(decoder, row, start, spc, columns, MAX_SPANS) {
        Ok(Some(s)) => s,
        Ok(None) => return true,
        Err(_) => return false,
    };
    let w = columns as f32;
    let pad = ((bottom - top) * 0.12).round().max(line);
    let (y0, y1) = (top + pad, bottom - pad);
    let size = TEXT_POINTS * scale;
    for span in spans {
        let color = p.decode[span.class.rem_euclid(8) as usize];
        let x0 = (((span.start as f64 - start) / spc) as f32).round();
        let x1 = ((((span.end as f64 + 1.0) - start) / spc) as f32).round().max(x0 + 1.0);
        let (cx0, cx1) = (x0.max(-line), x1.min(w + line));
        if cx1 <= cx0 {
            continue;
        }
        if span.dense {
            let mid = (y0 + y1) / 2.0;
            push(rects, cx0, mid - line, cx1 - cx0, 2.0 * line, color);
            continue;
        }
        push(rects, cx0, y0, cx1 - cx0, y1 - y0, color.alpha(0.28));
        push(rects, cx0, y0, cx1 - cx0, line, color);
        push(rects, cx0, y1 - line, cx1 - cx0, line, color);
        push(rects, x0, y0, line, y1 - y0, color);
        push(rects, x1 - line, y0, line, y1 - y0, color);
        // The longest text whose estimated width fits the visible box.
        let room = (cx1.min(w) - cx0.max(0.0)) - 6.0 * scale;
        if let Some(text) = span.texts.iter().find(|t| t.chars().count() as f32 * size * 0.6 <= room) {
            labels.push(Label {
                text: text.clone(),
                x: (cx0.max(0.0) + cx1.min(w)) / 2.0,
                y: ((y0 + y1) / 2.0 - size * 0.62).round(),
                align: Align::Center,
                size,
                color: p.fg,
                clip_left: cx0.max(0.0),
                clip_right: cx1.min(w),
            });
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::{AnnSpan, Busy, LogicColumns};

    /// Channel 0 is high everywhere.
    struct High;

    impl Source for High {
        fn displayed(&self, _mix: f32) -> Option<(RenderView, bool)> {
            None
        }
        fn revision(&self) -> u64 {
            0
        }
        fn samplerate(&self) -> Result<f64, Busy> {
            Ok(1e6)
        }
        fn logic_columns(&self, _c: i32, _s: f64, _spc: f64, columns: u32) -> Result<Option<LogicColumns>, Busy> {
            Ok(Some(LogicColumns {
                first_level: true,
                sample_count: 1000,
                columns: vec![column::DATA | column::LEVEL; columns as usize],
            }))
        }
        fn decode_spans(&self, _d: &str, _r: i32, _s: f64, _spc: f64, _c: u32, _m: u32) -> Result<Option<Vec<AnnSpan>>, Busy> {
            Ok(None)
        }
        fn on_change(&self, _wake: Box<dyn Fn() + Send + Sync>) -> Box<dyn Send> {
            Box::new(())
        }
    }

    fn rects_for(scroll_y: f32) -> Vec<Rect> {
        let view = RenderView { width: 50.0, samples_per_point: 1.0, offset_samples: 0.0, cursors: vec![], y_cursors: vec![], trigger: None };
        let lanes = [Lane { kind: LaneKind::Logic { channel: 0 }, y: 24.0, height: 40.0, color: None, axis: None }];
        let palette = Palette::default();
        let input = Input {
            width: 50,
            height: 60,
            scale: 1.0,
            view: &view,
            samplerate: 0.0,
            lanes: &lanes,
            palette: &palette,
            hover_x: None,
            ruler: 24.0,
            scroll_y,
            view_kind: View::Time,
            trace_color: None,
            marker: None,
            out_of_range: "",
            from_trigger: false,
        };
        build(&input, &High, &mut LaneCache::default()).rects
    }

    #[test]
    fn scrolled_lanes_move_up_and_never_cover_the_ruler() {
        // Unscrolled: the high level is at y 24 + 8 = 32.
        assert!(rects_for(0.0).iter().any(|r| r.rect[1] == 32.0 && r.rect[3] == 1.0));
        // Scrolled by 12: at y 20, inside the ruler, so cut; the lane's
        // bottom edge (y 63 - 12 = 51) is kept.
        let scrolled = rects_for(12.0);
        // (The ruler's own bottom line is the one rect above y 24.)
        let lane_rects: Vec<_> = scrolled.iter().filter(|r| r.rect[1] != 23.0).collect();
        assert!(lane_rects.iter().all(|r| r.rect[1] >= 24.0 && r.rect[1] + r.rect[3] <= 60.0), "{scrolled:?}");
        assert!(scrolled.iter().any(|r| r.rect[1] == 51.0));
        // Scrolled past the whole lane: nothing.
        assert!(rects_for(40.0).iter().all(|r| r.rect[1] == 23.0));
    }

    #[test]
    fn clip_cuts_to_the_rows() {
        let r = Rect { rect: [0.0, 10.0, 5.0, 20.0], color: [1.0; 4] };
        assert_eq!(clip_rect(r, 24.0, 100.0).unwrap().rect, [0.0, 24.0, 5.0, 6.0]);
        assert!(clip_rect(r, 30.0, 100.0).is_none());
    }
}
