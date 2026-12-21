//! The FFT view (`view: "spectrum"`): the spectrum on its own frequency axis,
//! with a vertical ruler of five divisions and a hover readout. PXTOOL's
//! `SpectrumTrace::paint_mid` and `paint_fore`, redrawn on the renderer's
//! rectangles: bars from each column's lowest to its highest bin, joined to
//! the neighbour so a peak reads as a line.
use crate::{
    ruler,
    scene::{Align, Input, Label, LaneCache, Scene, TEXT_POINTS, push},
    source::{Busy, Source, SpectrumColumns},
};
/// Divisions of the vertical ruler.
pub const VOL_DIVISIONS: u32 = 5;
const PREFIXES: [&str; 9] = ["", "", "", "", "K", "M", "G", "T", "P"];
/// The prefix and divisor a frequency reads in (PXTOOL's `format_freq`:
/// below 1 kHz plain Hz, then K, M, G, T, P).
fn unit_of(freq: f64) -> (&'static str, f64) {
    let order = (freq.log10().floor() as i32).clamp(-9, 15);
    let prefix = ((order + 9) as f64 / 3.0).floor() as usize;
    (PREFIXES[prefix], 10f64.powi((prefix as i32 * 3 - 9).max(0)))
}
/// A frequency as PXTOOL's `SpectrumTrace::format_freq` writes it:
/// `precision` decimals and an SI prefix, `0Hz` for zero.
pub fn format_freq(freq: f64, precision: usize) -> String {
    if !(freq > 0.0) {
        return "0Hz".into();
    }
    let (prefix, divider) = unit_of(freq);
    format!("{:.*}{}Hz", precision, freq / divider, prefix)
}
/// A tick's label: the prefix its value reads in and as many decimals as
/// `step` (the distance between ticks) needs in that prefix: `0Hz`, `500Hz`,
/// `1.5KHz`, `2MHz`.
pub fn tick_label(freq: f64, step: f64) -> String {
    if !(freq > 0.0) {
        return "0Hz".into();
    }
    let (prefix, divider) = unit_of(freq);
    let mut decimals = 0usize;
    let mut v = step / divider;
    while decimals < 4 && (v - v.round()).abs() > 1e-6 {
        v *= 10.0;
        decimals += 1;
    }
    format!("{:.*}{}Hz", decimals, freq / divider, prefix)
}
/// A magnitude in dBV; at or below the axis floor `vmin` it is the floor.
pub fn to_db(mag: f64, vmin: f64) -> f64 {
    if !(mag >= 10f64.powf(vmin / 20.0)) { vmin } else { 20.0 * mag.log10() }
}
/// Where the vertical axis starts and ends, in the unit of the Y mode:
/// volts (0 to full scale) or dBV (full scale down by the range).
fn axis(s: &SpectrumColumns) -> (f64, f64) {
    if s.y_mode == 0 {
        (0.0, s.vmax)
    } else {
        let top = 20.0 * s.vmax.log10();
        (top - s.dbv_range as f64, top)
    }
}
/// A magnitude as a fraction of the axis, 0 (bottom) to 1; `None` for NaN.
pub fn level(mag: f32, s: &SpectrumColumns) -> Option<f32> {
    if mag.is_nan() || !(s.vmax > 0.0) {
        return None;
    }
    let (lo, hi) = axis(s);
    let v = if s.y_mode == 0 { mag as f64 } else { to_db(mag as f64, lo) };
    Some((((v - lo) / (hi - lo)) as f32).clamp(0.0, 1.0))
}
/// The bin a column shows its frequency for: the first one it covers.
fn column_bin(s: &SpectrumColumns, column: usize) -> f64 {
    let a = (s.first_bin + column as f64 * s.bins_per_column).max(0.0);
    let bin = if s.bins_per_column >= 1.0 { a.ceil() } else { a.floor() };
    if s.dc_ignored { bin.max(1.0) } else { bin }
}
/// Builds the spectrum frame.
pub fn build(input: &Input<'_>, source: &dyn Source, cache: &mut LaneCache) -> Scene {
    let mut scene = Scene::default();
    let s = input.scale.max(0.01);
    let (w, h) = (input.width as f32, input.height as f32);
    let line = s.round().max(1.0);
    let p = input.palette;
    let ruler_h = (input.ruler * s).round().min(h);
    let spectrum = match source.spectrum(input.width) {
        Ok(Some(data)) => {
            cache.spectrum = Some((input.width, data.clone()));
            data
        }
        Ok(None) => {
            cache.spectrum = None;
            return scene;
        }
        Err(Busy) => {
            scene.busy = true;
            match &cache.spectrum {
                Some((columns, data)) if *columns == input.width => data.clone(),
                _ => return scene,
            }
        }
    };
    let bottom = h;
    let plot = (h - ruler_h - line).max(1.0);
    let y_of = |f: f32| bottom - line - (f.clamp(0.0, 1.0) * plot).round();
    let (lo, hi) = axis(&spectrum);
    // ---- frequency axis: ticks at 1, 2 or 5 steps, at least 90 points apart ----
    let width_pt = (w / s) as f64;
    let view_hz = spectrum.nyquist_hz * spectrum.scale;
    let offset_hz = spectrum.nyquist_hz * spectrum.offset;
    if view_hz > 0.0 && width_pt > 0.0 {
        let hz_per_pt = view_hz / width_pt;
        let step = ruler::major_step(hz_per_pt);
        for (f, x_pt) in ruler::major_ticks(offset_hz, hz_per_pt, width_pt, step) {
            let x = (x_pt as f32 * s).round();
            if x < -1.0 || x > w {
                continue;
            }
            push(&mut scene.rects, x, ruler_h, line, h - ruler_h, p.grid);
            if ruler_h > 0.0 {
                push(&mut scene.rects, x, ruler_h - 6.0 * s, line, 6.0 * s, p.fg);
                for m in 1..ruler::MINORS {
                    let xm = ((x_pt + m as f64 * step / hz_per_pt / ruler::MINORS as f64) as f32 * s).round();
                    push(&mut scene.rects, xm, ruler_h - 3.0 * s, line, 3.0 * s, p.fg.alpha(0.6));
                }
                scene.labels.push(Label {
                    text: tick_label(f.max(0.0), step),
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
    if ruler_h > 0.0 {
        push(&mut scene.rects, 0.0, ruler_h - line, w, line, p.grid);
    }
    // ---- vertical ruler: five divisions, labelled inside the right edge ----
    let text = TEXT_POINTS * s;
    let unit = if spectrum.y_mode == 0 { "" } else { "dbv" };
    for k in 1..=VOL_DIVISIONS {
        let f = k as f32 / VOL_DIVISIONS as f32;
        let y = y_of(f);
        push(&mut scene.rects, 0.0, y, w, line, p.grid);
        push(&mut scene.rects, w - 4.0 * s, y, 4.0 * s, line, p.fg);
        if y > ruler_h + text && y < bottom - text {
            let value = lo + (hi - lo) * f as f64;
            scene.labels.push(Label {
                text: format!("{value:.2}{unit}"),
                x: w - 6.0 * s,
                y: (y - text * 0.6).round(),
                align: Align::Right,
                size: text,
                color: p.fg,
                clip_left: 0.0,
                clip_right: w,
            });
        }
    }
    // ---- the spectrum ----
    let color = input.trace_color.unwrap_or(p.fg);
    let mut prev: Option<f32> = None;
    for (i, (&min, &max)) in spectrum.min.iter().zip(&spectrum.max).enumerate() {
        let (Some(a), Some(b)) = (level(max, &spectrum), level(min, &spectrum)) else {
            prev = None;
            continue;
        };
        let (top, low) = (y_of(a), y_of(b));
        let (mut y0, mut y1) = (top, low);
        // Join the neighbour's value so the peak's flank is a line.
        if let Some(c) = prev {
            y0 = y0.min(c);
            y1 = y1.max(c);
        }
        push(&mut scene.rects, i as f32, y0, line, y1 - y0 + line, color);
        prev = Some(((top + low) / 2.0).round());
    }
    // ---- delta frequency: the frequency step of one bin ----
    scene.labels.push(Label {
        text: format!(" \u{394} Freq: {}", format_freq(spectrum.bin_hz, 4)),
        x: w - 6.0 * s,
        y: (h - text * 1.25 - 3.0 * s).round(),
        align: Align::Right,
        size: text,
        color: p.fg,
        clip_left: 0.0,
        clip_right: w,
    });
    // ---- hover: a line, a dot on the value and `value@frequency` ----
    if let Some(hx) = input.hover_x {
        let x = (hx * s).round();
        let c = (x.max(0.0) as usize).min(spectrum.max.len().saturating_sub(1));
        push(&mut scene.rects, x, ruler_h, line, h - ruler_h, p.fg.alpha(0.35));
        if let Some(f) = spectrum.max.get(c).and_then(|m| level(*m, &spectrum)) {
            let mag = spectrum.max[c] as f64;
            let y = y_of(f);
            let dot = (3.0 * s).round().max(line);
            push(&mut scene.rects, x - (dot / 2.0).floor(), y - (dot / 2.0).floor(), dot, dot, p.fg);
            let value = if spectrum.y_mode == 0 { mag } else { to_db(mag, lo) };
            let freq = spectrum.bin_hz * column_bin(&spectrum, c);
            let text_value = format!("{value:.4}{unit}@{}", format_freq(freq, 4));
            // Right of the point, left of it near the right edge; above it, below near the top.
            let est = text_value.chars().count() as f32 * text * 0.6;
            let (lx, align) = if x + 6.0 * s + est > w { (x - 6.0 * s, Align::Right) } else { (x + 6.0 * s, Align::Left) };
            let ly = if y - text * 1.25 < ruler_h { y + 4.0 * s } else { y - text * 1.25 };
            scene.labels.push(Label {
                text: text_value,
                x: lx,
                y: ly.round(),
                align,
                size: text,
                color: p.fg,
                clip_left: 0.0,
                clip_right: w,
            });
        }
    }
    scene
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frequencies_read_like_pxtool() {
        assert_eq!(format_freq(0.0, 2), "0Hz");
        assert_eq!(format_freq(500.0, 2), "500.00Hz");
        assert_eq!(format_freq(1000.0, 2), "1.00KHz");
        assert_eq!(format_freq(2_500_000.0, 4), "2.5000MHz");
        assert_eq!(format_freq(0.5, 2), "0.50Hz");
        assert_eq!(format_freq(3.0e9, 1), "3.0GHz");
    }
    #[test]
    fn tick_labels_use_the_decimals_their_step_needs() {
        assert_eq!(tick_label(0.0, 500.0), "0Hz");
        assert_eq!(tick_label(500.0, 500.0), "500Hz");
        assert_eq!(tick_label(1500.0, 500.0), "1.5KHz");
        assert_eq!(tick_label(2000.0, 500.0), "2.0KHz");
        assert_eq!(tick_label(20_000.0, 10_000.0), "20KHz");
        assert_eq!(tick_label(2_000_000.0, 1_000_000.0), "2MHz");
    }
    #[test]
    fn db_clamps_at_the_floor() {
        assert!((to_db(1.0, -100.0) - 0.0).abs() < 1e-12);
        assert!((to_db(0.1, -100.0) + 20.0).abs() < 1e-9);
        assert_eq!(to_db(1e-9, -100.0), -100.0);
        assert_eq!(to_db(f64::NAN, -100.0), -100.0);
    }
    fn data(y_mode: i32) -> SpectrumColumns {
        SpectrumColumns { vmax: 1.0, y_mode, dbv_range: 100, ..SpectrumColumns::default() }
    }
    #[test]
    fn levels_map_both_axes() {
        let lin = data(0);
        assert_eq!(level(0.5, &lin), Some(0.5));
        assert_eq!(level(2.0, &lin), Some(1.0));
        assert_eq!(level(f32::NAN, &lin), None);
        let db = data(1);
        // 0 dBV is the top, -50 dBV the middle, the floor and below it the bottom.
        assert_eq!(level(1.0, &db), Some(1.0));
        assert!((level(0.0031622776, &db).unwrap() - 0.5).abs() < 1e-4);
        assert_eq!(level(1e-7, &db), Some(0.0));
        assert_eq!(level(0.0, &db), Some(0.0));
    }
    #[test]
    fn a_column_is_labelled_with_the_bin_it_starts_at() {
        let mut s = data(0);
        s.first_bin = 10.5;
        s.bins_per_column = 2.0;
        s.dc_ignored = false;
        assert_eq!(column_bin(&s, 0), 11.0);
        assert_eq!(column_bin(&s, 3), 17.0);
        s.bins_per_column = 0.25;
        assert_eq!(column_bin(&s, 3), 11.0);
        s.first_bin = 0.0;
        s.dc_ignored = true;
        assert_eq!(column_bin(&s, 0), 1.0);
    }
}
