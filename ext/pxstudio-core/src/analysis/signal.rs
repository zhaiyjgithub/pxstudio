//! Statistics and anomalies of one logic channel (design §6.7): `analyze_signal`,
//! `find_glitches`, `find_stalls`, `find_jitter`. Each reads a run iterator
//! once (jitter twice) and keeps O(1) state besides the result lists.
//! Widths and periods are in samples; the callers give the sample rate for
//! the thresholds that are in time.
use super::{
    common::{Capped, Edge, Segment, Summary, Welford, edges, ns, segments},
    data::Run,
};
/// The pulse-width histogram has this many logarithmic bins.
pub const HIST_BINS: usize = 16;
/// The bin of a pulse `width_ns` wide: bin `i` starts at `10^(i/2)` ns
/// (1, 3.2, 10, 32 ... ns); bin 0 also takes everything shorter and the last bin
/// everything longer.
pub fn hist_bin(width_ns: f64) -> usize {
    if width_ns <= 1.0 {
        return 0;
    }
    ((2.0 * width_ns.log10()).floor() as usize).min(HIST_BINS - 1)
}
/// The `[lower, upper)` bounds of bin `i` in ns; the last bin has no upper bound.
pub fn hist_bounds_ns(i: usize) -> (f64, Option<f64>) {
    let lower = if i == 0 { 0.0 } else { 10f64.powf(i as f64 / 2.0) };
    let upper = (i + 1 < HIST_BINS).then(|| 10f64.powf((i + 1) as f64 / 2.0));
    (lower, upper)
}
/// A stretch with no edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Idle {
    pub start: u64,
    pub len: u64,
    pub level: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct SignalStats {
    /// Samples in the range.
    pub samples: u64,
    pub edges: u64,
    pub rising: u64,
    pub falling: u64,
    pub high_samples: u64,
    /// The periods between rising edges (between falling edges when there are
    /// fewer than two rising ones), in samples.
    pub period: Option<Summary>,
    pub period_edge: Option<Edge>,
    /// Complete high and low pulses, in samples.
    pub high_width: Option<Summary>,
    pub low_width: Option<Summary>,
    /// Complete pulses (both polarities) per bin of [`hist_bin`].
    pub histogram: [u64; HIST_BINS],
    /// The longest stretch without an edge, the ends of the range included.
    pub longest_idle: Option<Idle>,
}
impl SignalStats {
    /// High samples over all samples.
    pub fn duty(&self) -> Option<f64> {
        (self.samples > 0).then(|| self.high_samples as f64 / self.samples as f64)
    }
}
/// The statistics of the range `start..=end` at `rate` Hz.
pub fn analyze_signal<I: Iterator<Item = Run>>(runs: I, start: u64, end: u64, rate: f64) -> SignalStats {
    let mut s = SignalStats {
        samples: 0,
        edges: 0,
        rising: 0,
        falling: 0,
        high_samples: 0,
        period: None,
        period_edge: None,
        high_width: None,
        low_width: None,
        histogram: [0; HIST_BINS],
        longest_idle: None,
    };
    let (mut high, mut low) = (Welford::default(), Welford::default());
    let (mut rise_period, mut fall_period) = (Welford::default(), Welford::default());
    let (mut last_rise, mut last_fall): (Option<u64>, Option<u64>) = (None, None);
    for seg in segments(runs, start, end) {
        s.samples += seg.len;
        if seg.level {
            s.high_samples += seg.len;
        }
        if s.longest_idle.is_none_or(|i| seg.len > i.len) {
            s.longest_idle = Some(Idle { start: seg.start, len: seg.len, level: seg.level });
        }
        if !seg.open_start {
            s.edges += 1;
            let (count, last, period) =
                if seg.level { (&mut s.rising, &mut last_rise, &mut rise_period) } else { (&mut s.falling, &mut last_fall, &mut fall_period) };
            *count += 1;
            if let Some(prev) = *last {
                period.push((seg.start - prev) as f64);
            }
            *last = Some(seg.start);
        }
        if seg.complete() {
            let width = if seg.level { &mut high } else { &mut low };
            width.push(seg.len as f64);
            s.histogram[hist_bin(ns(seg.len as f64, rate))] += 1;
        }
    }
    s.high_width = high.summary();
    s.low_width = low.summary();
    (s.period, s.period_edge) = if rise_period.count() > 0 || fall_period.count() == 0 {
        (rise_period.summary(), rise_period.count().gt(&0).then_some(Edge::Rising))
    } else {
        (fall_period.summary(), Some(Edge::Falling))
    };
    s
}
/// A pulse shorter than the threshold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Glitch {
    pub start: u64,
    pub width: u64,
    /// The pulse is high (a positive glitch) or low.
    pub level: bool,
}
/// The complete pulses narrower than `max_width_ns` (strictly), in time order.
/// A stretch cut by the range's start or end is not a pulse.
pub fn find_glitches<I: Iterator<Item = Run>>(runs: I, start: u64, end: u64, rate: f64, max_width_ns: f64, limit: usize) -> Capped<Glitch> {
    let mut out = Capped::new(limit);
    for seg in segments(runs, start, end).filter(Segment::complete) {
        if ns(seg.len as f64, rate) < max_width_ns {
            out.push(Glitch { start: seg.start, width: seg.len, level: seg.level });
        }
    }
    out
}
/// A stretch without an edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stall {
    pub start: u64,
    pub len: u64,
    pub level: bool,
    /// It touches the range's start (`open_start`) or end (`open_end`): the
    /// signal may have been still for longer.
    pub open_start: bool,
    pub open_end: bool,
}
/// The stretches without an edge of at least `min_duration_ns`, in time order,
/// the ones at the ends of the range included (marked open). A signal with no
/// edge at all is one stall over the whole range.
pub fn find_stalls<I: Iterator<Item = Run>>(runs: I, start: u64, end: u64, rate: f64, min_duration_ns: f64, limit: usize) -> Capped<Stall> {
    let mut out = Capped::new(limit);
    for seg in segments(runs, start, end) {
        if ns(seg.len as f64, rate) >= min_duration_ns {
            out.push(Stall { start: seg.start, len: seg.len, level: seg.level, open_start: seg.open_start, open_end: seg.open_end });
        }
    }
    out
}
/// A period that differs from the mean by more than the tolerance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outlier {
    /// The edge that ends the period.
    pub sample: u64,
    pub period: u64,
    /// Signed: (period - mean) / mean in percent.
    pub deviation_percent: f64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Jitter {
    pub edge: Edge,
    /// All periods of that edge, in samples. `max - min` is the peak-to-peak jitter.
    pub periods: Summary,
    pub outliers: Capped<Outlier>,
}
/// Compares each period with the mean period: `make` gives the runs of the
/// range, and is called twice (the mean first, then the outliers). `None`
/// when the signal has fewer than two edges of one direction.
pub fn find_jitter<I: Iterator<Item = Run>>(
    mut make: impl FnMut() -> I,
    start: u64,
    end: u64,
    rate: f64,
    tolerance_percent: f64,
    limit: usize,
) -> Option<Jitter> {
    let stats = analyze_signal(make(), start, end, rate);
    let (periods, edge) = (stats.period?, stats.period_edge?);
    let rising = edge == Edge::Rising;
    let mut outliers = Capped::new(limit);
    let mut last: Option<u64> = None;
    for r in edges(make(), start, end).filter(|r| r.level == rising) {
        if let Some(prev) = last {
            let p = r.sample - prev;
            let deviation = (p as f64 - periods.mean) / periods.mean * 100.0;
            if deviation.abs() > tolerance_percent {
                outliers.push(Outlier { sample: r.sample, period: p, deviation_percent: deviation });
            }
        }
        last = Some(r.sample);
    }
    Some(Jitter { edge, periods, outliers })
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::common::testing::runs;
    /// 100 MHz: one sample is 10 ns.
    const RATE: f64 = 100e6;
    /// A clock of `period` samples, `high` of them high, `cycles` times, from sample 0 (low first).
    fn clock(period: u64, high: u64, cycles: u64) -> Vec<u64> {
        let mut e = Vec::new();
        for c in 0..cycles {
            e.push(c * period + (period - high));
            e.push((c + 1) * period);
        }
        e.pop(); // the last falling edge is the range's end
        e
    }
    #[test]
    fn a_regular_square_wave() {
        // 10 cycles of 100 samples (1 MHz), 25 high.
        let e = clock(100, 25, 10);
        let end = 999;
        let s = analyze_signal(runs(0, false, &e).into_iter(), 0, end, RATE);
        assert_eq!(s.samples, 1000);
        assert_eq!((s.rising, s.falling, s.edges), (10, 9, 19));
        let p = s.period.unwrap();
        assert_eq!((p.count, p.min, p.max, p.mean, p.std), (9, 100.0, 100.0, 100.0, 0.0));
        assert_eq!(s.period_edge, Some(Edge::Rising));
        assert_eq!(s.duty(), Some(0.25));
        let h = s.high_width.unwrap();
        assert_eq!((h.count, h.min, h.max, h.mean), (9, 25.0, 25.0, 25.0));
        let l = s.low_width.unwrap();
        assert_eq!((l.count, l.min, l.max, l.mean), (9, 75.0, 75.0, 75.0));
        // 250 ns -> bin 4 (100..316 ns); 750 ns -> bin 5 (316 ns..1 us).
        assert_eq!(s.histogram[4], 9);
        assert_eq!(s.histogram[5], 9);
        assert_eq!(s.histogram.iter().sum::<u64>(), 18);
        assert_eq!(s.longest_idle.unwrap().len, 75);
    }
    #[test]
    fn longest_idle_includes_the_ends_and_flat_signals() {
        let s = analyze_signal(runs(0, true, &[10, 20]).into_iter(), 0, 999, RATE);
        assert_eq!(s.longest_idle, Some(Idle { start: 20, len: 980, level: true }));
        let flat = analyze_signal(runs(5, true, &[]).into_iter(), 5, 104, RATE);
        assert_eq!((flat.edges, flat.duty(), flat.period), (0, Some(1.0), None));
        assert_eq!(flat.longest_idle, Some(Idle { start: 5, len: 100, level: true }));
        let none = analyze_signal(std::iter::empty(), 0, 9, RATE);
        assert_eq!((none.samples, none.duty(), none.longest_idle), (0, None, None));
    }
    #[test]
    fn falling_periods_when_one_rising_edge() {
        // low, rises at 10, falls at 20, rises... only one rising edge but two falling.
        let s = analyze_signal(runs(0, true, &[10, 20, 30, 50]).into_iter(), 0, 99, RATE);
        assert_eq!((s.rising, s.falling), (2, 2));
        let s = analyze_signal(runs(0, true, &[10, 30, 40]).into_iter(), 0, 99, RATE);
        assert_eq!((s.rising, s.falling), (1, 2));
        assert_eq!(s.period_edge, Some(Edge::Falling));
        assert_eq!(s.period.unwrap().mean, 30.0);
    }
    #[test]
    fn three_known_glitches() {
        // A clock of 100 samples, 50 high, with a 2-sample low glitch at 1230 (in a high phase),
        // a 3-sample high glitch at 2310 (in a low phase) and a 1-sample low glitch at 3720.
        let mut e: Vec<u64> = Vec::new();
        for c in 0..40u64 {
            e.push(c * 100 + 50);
            e.push((c + 1) * 100);
        }
        // Rising edges at 50 + 100c, falling at 100 + 100c: high 50..100 within each period.
        // Glitch 1: low for 2 samples inside the high phase 1250..1300.
        let mut all = e.clone();
        let add = |all: &mut Vec<u64>, at: u64, w: u64| {
            all.push(at);
            all.push(at + w);
        };
        add(&mut all, 1260, 2);
        add(&mut all, 2320, 3); // high glitch in the low phase 2300..2350
        add(&mut all, 3770, 1); // low glitch in the high phase 3750..3800
        all.sort();
        let end = 3999;
        all.retain(|&x| x <= end);
        let g = find_glitches(runs(0, false, &all).into_iter(), 0, end, RATE, 50.0, 200);
        assert_eq!(g.total, 3);
        assert_eq!(
            g.items,
            vec![
                Glitch { start: 1260, width: 2, level: false },
                Glitch { start: 2320, width: 3, level: true },
                Glitch { start: 3770, width: 1, level: false },
            ]
        );
        // A threshold of 20 ns (2 samples) takes only the 1-sample one (strictly less).
        let g = find_glitches(runs(0, false, &all).into_iter(), 0, end, RATE, 20.0, 200);
        assert_eq!(g.items.iter().map(|x| x.start).collect::<Vec<_>>(), vec![3770]);
        // The limit keeps the first and counts all.
        let g = find_glitches(runs(0, false, &all).into_iter(), 0, end, RATE, 50.0, 2);
        assert_eq!((g.total, g.items.len(), g.truncated()), (3, 2, true));
    }
    #[test]
    fn the_cut_ends_are_not_pulses() {
        // Edges at 3 and 96 in 0..=99: the pulses at both ends are cut by the range.
        let g = find_glitches(runs(0, false, &[3, 96]).into_iter(), 0, 99, RATE, 100_000.0, 10);
        assert_eq!(g.total, 1);
        assert_eq!((g.items[0].start, g.items[0].width), (3, 93));
    }
    #[test]
    fn a_known_stall() {
        // 100-sample clock for 5 cycles, silent from 500 to 1500 (low), then 5 more cycles.
        let mut e = clock(100, 50, 5); // ends low at 450 after falling... last falling dropped
        e.push(500);
        e.push(1500 + 50);
        e.push(1600);
        let end = 1699;
        let stalls = find_stalls(runs(0, false, &e).into_iter(), 0, end, RATE, 5_000.0, 10);
        // 5 us = 500 samples: the quiet stretch 500..1550 and nothing else.
        assert_eq!(stalls.total, 1, "{stalls:?}");
        let s = stalls.items[0];
        assert_eq!((s.start, s.len, s.open_start, s.open_end), (500, 1050, false, false));
        // The threshold is inclusive.
        let at = find_stalls(runs(0, false, &e).into_iter(), 0, end, RATE, 10_500.0, 10);
        assert_eq!(at.total, 1);
        assert_eq!(find_stalls(runs(0, false, &e).into_iter(), 0, end, RATE, 10_510.0, 10).total, 0);
    }
    #[test]
    fn a_flat_signal_is_one_open_stall() {
        let s = find_stalls(runs(0, true, &[]).into_iter(), 0, 999, RATE, 1000.0, 10);
        assert_eq!(s.total, 1);
        assert_eq!((s.items[0].len, s.items[0].open_start, s.items[0].open_end), (1000, true, true));
    }
    #[test]
    fn known_jitter() {
        // 20 rising edges 100 samples apart, then edge 10 is 15 samples late and the next on time.
        let mut rising: Vec<u64> = (1..=20).map(|i| i * 100).collect();
        rising[9] += 15; // the period ending at 1015 is 115, the next is 85
        let mut e = Vec::new();
        for r in &rising {
            e.push(*r);
            e.push(*r + 50);
        }
        e.pop();
        let end = 2199;
        let make = || runs(0, false, &e).into_iter();
        let j = find_jitter(make, 0, end, RATE, 10.0, 200).unwrap();
        assert_eq!(j.edge, Edge::Rising);
        assert_eq!((j.periods.count, j.periods.min, j.periods.max), (19, 85.0, 115.0));
        // The mean is exactly 100: first and last edges are 1900 apart.
        assert!((j.periods.mean - 100.0).abs() < 1e-9);
        assert_eq!(j.outliers.total, 2);
        assert_eq!(j.outliers.items[0].sample, 1015);
        assert_eq!(j.outliers.items[0].period, 115);
        assert!((j.outliers.items[0].deviation_percent - 15.0).abs() < 1e-9);
        assert_eq!(j.outliers.items[1].period, 85);
        assert!((j.outliers.items[1].deviation_percent + 15.0).abs() < 1e-9);
        // The peak-to-peak jitter and the standard deviation: sqrt((2 * 15^2) / 19).
        assert!((j.periods.std - (450.0f64 / 19.0).sqrt()).abs() < 1e-9);
        // A looser tolerance finds none; a tighter one still finds these two.
        assert_eq!(find_jitter(make, 0, end, RATE, 20.0, 200).unwrap().outliers.total, 0);
        assert_eq!(find_jitter(make, 0, end, RATE, 1.0, 200).unwrap().outliers.total, 2);
        // No periods: no jitter.
        assert!(find_jitter(|| runs(0, false, &[10]).into_iter(), 0, 99, RATE, 10.0, 10).is_none());
    }
}
