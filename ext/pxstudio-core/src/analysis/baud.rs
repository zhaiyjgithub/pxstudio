//! `estimate_baud_rate` (design §6.7): the bit width of a serial line from its pulse widths.
use std::collections::BTreeMap;
use super::{common::segments, data::Run};
/// The standard rates an estimate is compared with.
pub const STANDARD_RATES: [u32; 18] =
    [300, 600, 1200, 2400, 4800, 9600, 14400, 19200, 38400, 57600, 115200, 230400, 460800, 921600, 1_000_000, 1_500_000, 2_000_000, 3_000_000];
/// How many different pulse widths are kept; the longest ones are dropped first, since the
/// bit width is among the shortest.
const DISTINCT_MAX: usize = 4096;
/// A cluster starts with its shortest width and takes widths up to this multiple of it.
const CLUSTER_RATIO: f64 = 1.25;
/// A cluster with fewer pulses than this share of all (and than 2) is noise, not the bit width.
const MIN_SHARE: f64 = 0.01;
/// A pulse counts as a whole number of bits when it is this close to one (in bits).
const MULTIPLE_TOLERANCE: f64 = 0.2;
#[derive(Debug, Clone, PartialEq)]
pub struct BaudEstimate {
    /// The bit width in samples.
    pub bit_samples: f64,
    pub baud: f64,
    /// The closest of [`STANDARD_RATES`].
    pub nearest_standard: u32,
    /// `(baud - standard) / standard` in percent.
    pub deviation_percent: f64,
    /// 0 to 1: how tight the shortest cluster is, times the share of pulses that are
    /// a whole number of bits long.
    pub confidence: f64,
    /// Pulses read, and the ones in the cluster the bit width comes from.
    pub pulses: u64,
    pub cluster_pulses: u64,
    /// The pulse width range of that cluster, in samples.
    pub cluster_min: u64,
    pub cluster_max: u64,
}
/// Estimates the baud rate of the range from its complete pulses; `None` when there are
/// fewer than 2 pulses or no cluster is big enough.
pub fn estimate_baud_rate<I: Iterator<Item = Run>>(runs: I, start: u64, end: u64, rate: f64) -> Option<BaudEstimate> {
    let mut widths: BTreeMap<u64, u64> = BTreeMap::new();
    let mut pulses = 0u64;
    for seg in segments(runs, start, end).filter(|s| s.complete()) {
        pulses += 1;
        *widths.entry(seg.len).or_insert(0) += 1;
        if widths.len() > DISTINCT_MAX {
            widths.pop_last();
        }
    }
    if pulses < 2 {
        return None;
    }
    // Clusters, shortest first: (first width, last width, pulses, sum of widths, sum of squares).
    let mut clusters: Vec<(u64, u64, u64, f64, f64)> = Vec::new();
    for (&w, &n) in &widths {
        match clusters.last_mut() {
            Some(c) if (w as f64) <= c.0 as f64 * CLUSTER_RATIO => {
                c.1 = w;
                c.2 += n;
                c.3 += w as f64 * n as f64;
                c.4 += (w as f64).powi(2) * n as f64;
            }
            _ => clusters.push((w, w, n, w as f64 * n as f64, (w as f64).powi(2) * n as f64)),
        }
    }
    let need = ((pulses as f64 * MIN_SHARE).ceil() as u64).max(2);
    let &(lo, hi, count, sum, sum_sq) = clusters.iter().find(|c| c.2 >= need)?;
    let mean = sum / count as f64;
    let std = (sum_sq / count as f64 - mean * mean).max(0.0).sqrt();
    let multiples: u64 = widths
        .iter()
        .filter(|&(&w, _)| {
            let bits = w as f64 / mean;
            bits >= 1.0 - MULTIPLE_TOLERANCE && (bits - bits.round()).abs() <= MULTIPLE_TOLERANCE
        })
        .map(|(_, &n)| n)
        .sum();
    let tight = (1.0 - std / mean).clamp(0.0, 1.0);
    let baud = rate / mean;
    let nearest = STANDARD_RATES
        .iter()
        .copied()
        .min_by(|a, b| ((baud / *a as f64).ln().abs()).total_cmp(&(baud / *b as f64).ln().abs()))
        .expect("the table is not empty");
    Some(BaudEstimate {
        bit_samples: mean,
        baud,
        nearest_standard: nearest,
        deviation_percent: (baud - nearest as f64) / nearest as f64 * 100.0,
        confidence: tight * multiples as f64 / pulses as f64,
        pulses,
        cluster_pulses: count,
        cluster_min: lo,
        cluster_max: hi,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    /// The edges of a UART 8N1 stream of `bytes` (idle high, a gap of `gap_bits` between
    /// bytes) at `baud`, sampled at `rate`: the sample of each edge, starting from the
    /// idle-high level.
    fn uart(bytes: &[u8], baud: f64, rate: f64, gap_bits: f64) -> Vec<u64> {
        let bit = rate / baud;
        let mut level = true;
        let mut t = 20.0 * bit; // idle
        let mut edges = Vec::new();
        let put = |t: &mut f64, bits: f64, l: bool, level: &mut bool, edges: &mut Vec<u64>| {
            if l != *level {
                edges.push(t.round() as u64);
                *level = l;
            }
            *t += bits * bit;
        };
        for &b in bytes {
            put(&mut t, 1.0, false, &mut level, &mut edges); // start
            for i in 0..8 {
                put(&mut t, 1.0, (b >> i) & 1 == 1, &mut level, &mut edges);
            }
            put(&mut t, 1.0, true, &mut level, &mut edges); // stop
            t += gap_bits * bit;
        }
        edges
    }
    fn estimate(bytes: &[u8], baud: f64, rate: f64) -> Option<BaudEstimate> {
        let e = uart(bytes, baud, rate, 3.0);
        let end = e.last().unwrap() + (rate / baud * 30.0) as u64;
        let r: Vec<Run> = std::iter::once(Run { sample: 0, level: true })
            .chain(e.iter().enumerate().map(|(i, &s)| Run { sample: s, level: i % 2 == 1 }))
            .collect();
        estimate_baud_rate(r.into_iter(), 0, end, rate)
    }
    #[test]
    fn uart_8n1_at_115200() {
        let text = b"Hello, PXStudio! The quick brown fox jumps over the lazy dog.\x55\xAA\x00\xFF";
        // 10 MHz: 86.8 samples per bit, widths of 86 or 87 samples per bit.
        let r = estimate(text, 115_200.0, 10e6).unwrap();
        assert_eq!(r.nearest_standard, 115_200);
        assert!((r.baud - 115_200.0).abs() / 115_200.0 < 0.01, "{r:?}");
        assert!(r.deviation_percent.abs() < 1.0);
        assert!(r.confidence > 0.9, "{r:?}");
        assert!((r.cluster_min..=r.cluster_max).contains(&87));
        // Another rate and another sample rate.
        let r = estimate(text, 9_600.0, 1e6).unwrap();
        assert_eq!(r.nearest_standard, 9_600);
        assert!((r.baud - 9_600.0).abs() / 9_600.0 < 0.01, "{r:?}");
        let r = estimate(text, 1_000_000.0, 100e6).unwrap();
        assert_eq!(r.nearest_standard, 1_000_000);
    }
    #[test]
    fn a_glitch_does_not_become_the_bit_width() {
        let e = uart(b"Hello, PXStudio! The quick brown fox", 115_200.0, 10e6, 3.0);
        let mut edges = e.clone();
        // A 3-sample pulse inside the idle gap before the first byte.
        edges.splice(0..0, [100, 103]);
        let mut level = true;
        let r: Vec<Run> = std::iter::once(Run { sample: 0, level })
            .chain(edges.iter().map(|&s| {
                level = !level;
                Run { sample: s, level }
            }))
            .collect();
        let end = edges.last().unwrap() + 3000;
        let est = estimate_baud_rate(r.into_iter(), 0, end, 10e6).unwrap();
        assert_eq!(est.nearest_standard, 115_200, "{est:?}");
    }
    #[test]
    fn too_few_pulses() {
        assert!(estimate_baud_rate(std::iter::empty(), 0, 99, 1e6).is_none());
        let r = vec![Run { sample: 0, level: true }, Run { sample: 10, level: false }];
        assert!(estimate_baud_rate(r.into_iter(), 0, 99, 1e6).is_none());
    }
}
