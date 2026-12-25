//! `analyze_dso` (design §6.7): voltage statistics, rise and fall times, overshoot and the
//! spectrum peaks of an oscilloscope channel, from its values in mV.
//!
//! The spectrum is computed here (a Hann-windowed radix-2 FFT of the first 65536 points at
//! most), because `api::functions` returns the FFT options and not its bins.
use super::common::{Summary, Welford};
/// The longest FFT.
pub const FFT_MAX: usize = 65_536;
#[derive(Debug, Clone, PartialEq)]
pub struct DsoStats {
    pub points: u64,
    pub min_mv: f64,
    pub max_mv: f64,
    pub vpp_mv: f64,
    pub mean_mv: f64,
    pub rms_mv: f64,
    /// The median of the values above / below the middle: the high and low levels.
    pub top_mv: f64,
    pub base_mv: f64,
    /// How far the maximum is above the top, and the minimum below the base, in percent of the amplitude (top - base).
    pub overshoot_percent: f64,
    pub undershoot_percent: f64,
    /// Rise and fall times between 10% and 90% of the amplitude, in seconds, `None` when no such edge is in the range.
    pub rise_s: Option<Summary>,
    pub fall_s: Option<Summary>,
}
/// Statistics of `values` (mV) sampled at `rate` Hz. `None` when there are none.
pub fn dso_stats(values: &[f64], rate: f64) -> Option<DsoStats> {
    if values.is_empty() {
        return None;
    }
    let n = values.len() as f64;
    let (mut min, mut max, mut sum, mut sq) = (f64::INFINITY, f64::NEG_INFINITY, 0.0, 0.0);
    for &v in values {
        min = min.min(v);
        max = max.max(v);
        sum += v;
        sq += v * v;
    }
    let mid = (min + max) / 2.0;
    // The levels are the medians of the halves, so ramps and spikes do not move them.
    let (mut upper, mut lower): (Vec<f64>, Vec<f64>) = values.iter().partition(|&&v| v > mid);
    let top = median(&mut upper).unwrap_or(max);
    let base = median(&mut lower).unwrap_or(min);
    let amplitude = top - base;
    let (overshoot, undershoot, rise, fall) = if amplitude > 0.0 {
        let lo = base + 0.1 * amplitude;
        let hi = base + 0.9 * amplitude;
        let neg: Vec<f64> = values.iter().map(|v| -v).collect();
        (
            ((max - top) / amplitude * 100.0).max(0.0),
            ((base - min) / amplitude * 100.0).max(0.0),
            transit_times(values, lo, hi, rate),
            transit_times(&neg, -hi, -lo, rate),
        )
    } else {
        (0.0, 0.0, None, None)
    };
    Some(DsoStats {
        points: values.len() as u64,
        min_mv: min,
        max_mv: max,
        vpp_mv: max - min,
        mean_mv: sum / n,
        rms_mv: (sq / n).sqrt(),
        top_mv: top,
        base_mv: base,
        overshoot_percent: overshoot,
        undershoot_percent: undershoot,
        rise_s: rise,
        fall_s: fall,
    })
}
fn median(v: &mut [f64]) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    let k = v.len() / 2;
    Some(*v.select_nth_unstable_by(k, f64::total_cmp).1)
}
/// Times in seconds a rising edge takes from `lo` to `hi`, by linear interpolation between samples.
/// An edge that falls back below `lo` before reaching `hi` is not counted.
fn transit_times(values: &[f64], lo: f64, hi: f64, rate: f64) -> Option<Summary> {
    let mut w = Welford::default();
    let mut from: Option<f64> = None;
    let at = |i: usize, level: f64| (i - 1) as f64 + (level - values[i - 1]) / (values[i] - values[i - 1]);
    for i in 1..values.len() {
        let (a, b) = (values[i - 1], values[i]);
        if from.is_none() && a < lo && b >= lo {
            from = Some(at(i, lo));
        }
        if let Some(t) = from {
            if a < hi && b >= hi {
                w.push((at(i, hi) - t) / rate);
                from = None;
            } else if b < lo {
                from = None;
            }
        }
    }
    w.summary()
}
/// A peak of the spectrum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Peak {
    pub frequency_hz: f64,
    /// The amplitude of the sine at that frequency, in mV.
    pub amplitude_mv: f64,
}
/// The `count` strongest peaks (local maxima, the DC bin left out) of the spectrum of `values`
/// (mV) sampled at `rate` Hz, strongest first. Uses the longest power of two of points, at most
/// [`FFT_MAX`], from the start. Empty when there are fewer than 8 points.
pub fn fft_peaks(values: &[f64], rate: f64, count: usize) -> Vec<Peak> {
    let n = values.len().min(FFT_MAX);
    let n = if n < 8 { return Vec::new() } else { 1usize << (usize::BITS - 1 - n.leading_zeros()) };
    let mean = values[..n].iter().sum::<f64>() / n as f64;
    let window: Vec<f64> = (0..n).map(|i| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n as f64).cos()).collect();
    let gain: f64 = window.iter().sum();
    let mut re: Vec<f64> = values[..n].iter().zip(&window).map(|(v, w)| (v - mean) * w).collect();
    let mut im = vec![0.0; n];
    fft(&mut re, &mut im);
    let mag: Vec<f64> = (0..=n / 2).map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt() * 2.0 / gain).collect();
    let mut peaks: Vec<(usize, f64)> =
        (1..n / 2).filter(|&k| mag[k] > mag[k - 1] && mag[k] >= mag[k + 1] && mag[k] > 0.0).map(|k| (k, mag[k])).collect();
    peaks.sort_by(|a, b| b.1.total_cmp(&a.1));
    peaks
        .into_iter()
        .take(count)
        .map(|(k, m)| {
            // Parabolic interpolation of the peak's position.
            let (a, b, c) = (mag[k - 1], mag[k], mag[k + 1]);
            let denom = a - 2.0 * b + c;
            let shift = if denom.abs() > 1e-12 { 0.5 * (a - c) / denom } else { 0.0 };
            Peak { frequency_hz: (k as f64 + shift) * rate / n as f64, amplitude_mv: m - 0.25 * (a - c) * shift }
        })
        .collect()
}
/// In-place radix-2 FFT; the length is a power of two.
fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = -2.0 * std::f64::consts::PI / len as f64;
        let (wr, wi) = (angle.cos(), angle.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0, 0.0);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let next = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = next;
            }
        }
        len <<= 1;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// A trapezoid pulse train: low 0 mV, high 1000 mV, edges taking `edge` samples, `high` samples
    /// high, `low` samples low, `cycles` times.
    fn trapezoid(edge: usize, high: usize, low: usize, cycles: usize) -> Vec<f64> {
        let mut v = Vec::new();
        for _ in 0..cycles {
            v.extend(std::iter::repeat_n(0.0, low));
            // Rising: from 0 to 1000 in `edge` samples (the first sample is 0).
            v.extend((0..edge).map(|i| 1000.0 * i as f64 / edge as f64));
            v.extend(std::iter::repeat_n(1000.0, high));
            v.extend((0..edge).map(|i| 1000.0 * (edge - i) as f64 / edge as f64));
        }
        v
    }
    #[test]
    fn vpp_rms_mean_and_edge_times() {
        // Linear edges of 10 samples at 1 MS/s: 0 to 1000 mV in 10 us, so 10% to 90% takes 8 us.
        let v = trapezoid(10, 40, 40, 5);
        let s = dso_stats(&v, 1e6).unwrap();
        assert_eq!((s.min_mv, s.max_mv, s.vpp_mv), (0.0, 1000.0, 1000.0));
        let mean = v.iter().sum::<f64>() / v.len() as f64;
        assert!((s.mean_mv - mean).abs() < 1e-9);
        let rms = (v.iter().map(|x| x * x).sum::<f64>() / v.len() as f64).sqrt();
        assert!((s.rms_mv - rms).abs() < 1e-9);
        let rise = s.rise_s.unwrap();
        assert_eq!(rise.count, 5);
        assert!((rise.mean - 8e-6).abs() < 1e-12 && rise.std < 1e-12, "{rise:?}");
        let fall = s.fall_s.unwrap();
        assert_eq!(fall.count, 5);
        assert!((fall.mean - 8e-6).abs() < 1e-12, "{fall:?}");
        assert!(s.overshoot_percent.abs() < 1e-9 && s.undershoot_percent.abs() < 1e-9);
    }
    #[test]
    fn overshoot_and_undershoot() {
        // A flat 1000 mV top with one spike to 1100 and a flat 0 base with one dip to -50.
        let mut v = trapezoid(2, 50, 50, 2);
        let top = v.iter().position(|&x| x == 1000.0).unwrap() + 10;
        v[top] = 1100.0;
        v[3] = -50.0;
        let s = dso_stats(&v, 1e6).unwrap();
        assert_eq!((s.max_mv, s.min_mv), (1100.0, -50.0));
        // The top and base are means, so the spike moves them a little: the overshoot is near 10%.
        assert!((s.overshoot_percent - 10.0).abs() < 1.0, "{}", s.overshoot_percent);
        assert!((s.undershoot_percent - 5.0).abs() < 1.0, "{}", s.undershoot_percent);
    }
    #[test]
    fn a_flat_line_has_no_edges() {
        let s = dso_stats(&[100.0; 50], 1e6).unwrap();
        assert_eq!((s.vpp_mv, s.rms_mv, s.mean_mv), (0.0, 100.0, 100.0));
        assert!(s.rise_s.is_none() && s.fall_s.is_none());
        assert!(dso_stats(&[], 1e6).is_none());
    }
    #[test]
    fn spectrum_peaks_of_two_sines() {
        // 100 kS/s: 1 kHz at 500 mV and 5 kHz at 200 mV plus 300 mV DC, 8192 points.
        let rate = 100e3;
        let v: Vec<f64> = (0..8192)
            .map(|i| {
                let t = i as f64 / rate;
                300.0 + 500.0 * (2.0 * std::f64::consts::PI * 1000.0 * t).sin() + 200.0 * (2.0 * std::f64::consts::PI * 5000.0 * t).sin()
            })
            .collect();
        let p = fft_peaks(&v, rate, 2);
        assert_eq!(p.len(), 2);
        assert!((p[0].frequency_hz - 1000.0).abs() < 20.0, "{p:?}");
        assert!((p[0].amplitude_mv - 500.0).abs() < 25.0, "{p:?}");
        assert!((p[1].frequency_hz - 5000.0).abs() < 20.0, "{p:?}");
        assert!((p[1].amplitude_mv - 200.0).abs() < 15.0, "{p:?}");
        assert!(fft_peaks(&v[..4], rate, 2).is_empty());
    }
}
