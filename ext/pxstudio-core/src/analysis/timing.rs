//! Timing between two channels (design §6.7): `measure_delay` and
//! `check_setup_hold`. Both merge the edges of two run iterators in time
//! order and keep O(1) state besides the result lists.
use std::{collections::VecDeque, iter::Peekable};
use super::{
    common::{Capped, EdgeFilter, Summary, Welford, edges},
    data::Run,
};
/// One matched pair of edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DelaySample {
    pub from_sample: u64,
    pub to_sample: u64,
    pub delay: u64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct DelayStats {
    /// The `from` edges taken.
    pub from_edges: u64,
    /// The ones that got a `to` edge before the next `from` edge.
    pub matched: u64,
    /// The ones that did not (the next `from` edge came first, or the range ended).
    pub unmatched: u64,
    /// In samples.
    pub delay: Option<Summary>,
    /// The longest delays, longest first.
    pub worst: Vec<DelaySample>,
}
/// For each `from` edge of the kind `from_edge`, the next `to` edge of the kind `to_edge` at the
/// same sample or later and before the next `from` edge. `worst_n` is how many of the longest
/// delays are kept.
pub fn measure_delay<A, B>(
    from: A,
    from_edge: EdgeFilter,
    to: B,
    to_edge: EdgeFilter,
    start: u64,
    end: u64,
    worst_n: usize,
) -> DelayStats
where
    A: Iterator<Item = Run>,
    B: Iterator<Item = Run>,
{
    let mut f = edges(from, start, end).peekable();
    let mut t = edges(to, start, end).peekable();
    let mut stats = Welford::default();
    let mut worst: Vec<DelaySample> = Vec::new();
    let (mut from_edges, mut matched, mut unmatched) = (0, 0, 0);
    let mut pending: Option<u64> = None;
    loop {
        // Once the `from` edges are used up and the last one is matched, the rest of `to` is of no use.
        if f.peek().is_none() && pending.is_none() {
            break;
        }
        let take_from = match (f.peek(), t.peek()) {
            (None, None) => break,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (Some(a), Some(b)) => a.sample <= b.sample,
        };
        if take_from {
            let e = f.next().expect("peeked");
            if from_edge.matches(e.level) {
                if pending.is_some() {
                    unmatched += 1;
                }
                pending = Some(e.sample);
                from_edges += 1;
            }
        } else {
            let e = t.next().expect("peeked");
            if to_edge.matches(e.level) {
                if let Some(p) = pending.take() {
                    matched += 1;
                    let delay = e.sample - p;
                    stats.push(delay as f64);
                    keep_worst(&mut worst, DelaySample { from_sample: p, to_sample: e.sample, delay }, worst_n);
                }
            }
        }
    }
    if pending.is_some() {
        unmatched += 1;
    }
    DelayStats { from_edges, matched, unmatched, delay: stats.summary(), worst }
}
/// Inserts into a list kept longest-first and at most `n` long; ties keep the earlier.
fn keep_worst(worst: &mut Vec<DelaySample>, s: DelaySample, n: usize) {
    if n == 0 {
        return;
    }
    let at = worst.partition_point(|w| w.delay >= s.delay);
    if at < n {
        worst.insert(at, s);
        worst.truncate(n);
    }
}
/// A clock edge that breaks the setup or the hold time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Violation {
    pub clock_sample: u64,
    /// The data edge before the clock edge, if any in the range.
    pub prev_data: Option<u64>,
    /// The data edge at or after the clock edge, if any in the range.
    pub next_data: Option<u64>,
    /// Samples from the previous data edge to the clock edge.
    pub setup: Option<u64>,
    /// Samples from the clock edge to the next data edge.
    pub hold: Option<u64>,
    pub setup_violated: bool,
    pub hold_violated: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct SetupHold {
    pub clock_edges: u64,
    /// Clock edges with neither time broken.
    pub passed: u64,
    pub violations: Capped<Violation>,
    /// Setup times seen (a clock edge with no earlier data edge has none), in samples.
    pub setup: Option<Summary>,
    /// Hold times seen. A clock edge whose hold requirement was met before the next data edge
    /// is not in it, because its hold time is not read, only known to be long enough.
    pub hold: Option<Summary>,
}
struct Pending {
    clock: u64,
    prev: Option<u64>,
}
/// Checks every `clock_edge` of the clock channel against the data channel's edges (both
/// directions). Setup is the time from the last data edge before the clock edge (a data edge at
/// the same sample counts for hold, as the next one); hold is the time to the next data edge. A
/// time that cannot be read (no data edge in the range on that side) is not a violation. The
/// requirements are in samples; a time shorter than one is a violation.
pub fn check_setup_hold<A, B>(
    clock: A,
    clock_edge: EdgeFilter,
    data: B,
    start: u64,
    end: u64,
    setup_samples: f64,
    hold_samples: f64,
    limit: usize,
) -> SetupHold
where
    A: Iterator<Item = Run>,
    B: Iterator<Item = Run>,
{
    let mut c: Peekable<_> = edges(clock, start, end).peekable();
    let mut d: Peekable<_> = edges(data, start, end).peekable();
    let mut out = SetupHold { clock_edges: 0, passed: 0, violations: Capped::new(limit), setup: None, hold: None };
    let (mut setup_stat, mut hold_stat) = (Welford::default(), Welford::default());
    let mut last_data: Option<u64> = None;
    let mut waiting: VecDeque<Pending> = VecDeque::new();
    loop {
        // A clock edge goes first at the same sample: the data edge then counts for its hold time.
        let take_clock = match (c.peek(), d.peek()) {
            (None, _) => break,
            (Some(_), None) => true,
            (Some(a), Some(b)) => a.sample <= b.sample,
        };
        if take_clock {
            let e = c.next().expect("peeked");
            if !clock_edge.matches(e.level) {
                continue;
            }
            out.clock_edges += 1;
            // Waiting edges whose hold time is already long enough are settled without a next edge.
            while let Some(front) = waiting.front() {
                if ((e.sample - front.clock) as f64) < hold_samples {
                    break;
                }
                let front = waiting.pop_front().expect("front");
                // Long enough: hold is only known to be at least this, so it is not read.
                settle(&front, None, &mut out, &mut setup_stat, &mut hold_stat, (setup_samples, hold_samples));
            }
            waiting.push_back(Pending { clock: e.sample, prev: last_data });
        } else {
            let e = d.next().expect("peeked");
            while let Some(p) = waiting.pop_front() {
                settle(&p, Some(e.sample), &mut out, &mut setup_stat, &mut hold_stat, (setup_samples, hold_samples));
            }
            last_data = Some(e.sample);
        }
    }
    while let Some(p) = waiting.pop_front() {
        // The data has no more edges, or they are not read: the hold time is not known.
        settle(&p, None, &mut out, &mut setup_stat, &mut hold_stat, (setup_samples, hold_samples));
    }
    out.setup = setup_stat.summary();
    out.hold = hold_stat.summary();
    out
}
/// Settles one clock edge: `next` is the next data edge, or none when the hold time is not read.
fn settle(p: &Pending, next: Option<u64>, out: &mut SetupHold, setup_stat: &mut Welford, hold_stat: &mut Welford, need: (f64, f64)) {
    let setup = p.prev.map(|d| p.clock - d);
    let hold = next.map(|n| n - p.clock);
    if let Some(s) = setup {
        setup_stat.push(s as f64);
    }
    if let Some(h) = hold {
        hold_stat.push(h as f64);
    }
    let setup_violated = setup.is_some_and(|s| (s as f64) < need.0);
    let hold_violated = hold.is_some_and(|h| (h as f64) < need.1);
    if setup_violated || hold_violated {
        out.violations.push(Violation { clock_sample: p.clock, prev_data: p.prev, next_data: next, setup, hold, setup_violated, hold_violated });
    } else {
        out.passed += 1;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::common::testing::runs;
    /// Edges every `period` samples from `first`, `count` of them (low first).
    fn train(first: u64, period: u64, count: u64) -> Vec<u64> {
        (0..count).map(|i| first + i * period).collect()
    }
    #[test]
    fn a_known_delay() {
        // `a` rises every 100 samples (20 rising edges, falling 50 later); `b` follows 7 samples late.
        let a: Vec<u64> = (0..20).flat_map(|i| [100 + i * 100, 150 + i * 100]).collect();
        let b: Vec<u64> = a.iter().map(|x| x + 7).collect();
        let end = 2499;
        let r = measure_delay(
            runs(0, false, &a).into_iter(),
            EdgeFilter::Rising,
            runs(0, false, &b).into_iter(),
            EdgeFilter::Rising,
            0,
            end,
            3,
        );
        assert_eq!((r.from_edges, r.matched, r.unmatched), (20, 20, 0));
        let d = r.delay.unwrap();
        assert_eq!((d.count, d.min, d.max, d.mean, d.std), (20, 7.0, 7.0, 7.0, 0.0));
        assert_eq!(r.worst.len(), 3);
        // Falling to falling also 7; any to any: 40 pairs of 7.
        let any = measure_delay(runs(0, false, &a).into_iter(), EdgeFilter::Any, runs(0, false, &b).into_iter(), EdgeFilter::Any, 0, end, 1);
        assert_eq!((any.matched, any.delay.unwrap().mean), (40, 7.0));
    }
    #[test]
    fn delay_with_one_slow_edge_and_a_lost_one() {
        // from rises at 100, 200, 300, 400; to rises 10 later, except: 200 -> 40 later, 300 -> never.
        let from: Vec<u64> = [100, 150, 200, 250, 300, 350, 400, 450].to_vec();
        let to: Vec<u64> = [110, 160, 240, 290, 410, 460].to_vec();
        let r = measure_delay(runs(0, false, &from).into_iter(), EdgeFilter::Rising, runs(0, false, &to).into_iter(), EdgeFilter::Rising, 0, 999, 2);
        assert_eq!((r.from_edges, r.matched, r.unmatched), (4, 3, 1));
        let d = r.delay.unwrap();
        assert_eq!((d.min, d.max), (10.0, 40.0));
        assert_eq!(r.worst[0], DelaySample { from_sample: 200, to_sample: 240, delay: 40 });
        assert_eq!(r.worst[1].delay, 10);
        assert_eq!(r.worst[1].from_sample, 100, "ties keep the earlier");
    }
    #[test]
    fn delay_of_zero_and_of_nothing() {
        let a = [10u64, 20];
        let r = measure_delay(runs(0, false, &a).into_iter(), EdgeFilter::Rising, runs(0, false, &a).into_iter(), EdgeFilter::Rising, 0, 99, 5);
        assert_eq!(r.delay.unwrap().max, 0.0);
        let none = measure_delay(runs(0, false, &[]).into_iter(), EdgeFilter::Any, runs(0, false, &a).into_iter(), EdgeFilter::Any, 0, 99, 5);
        assert_eq!((none.from_edges, none.matched, none.delay), (0, 0, None));
    }
    #[test]
    fn known_setup_and_hold_violations() {
        // The clock rises at 100, 200, ..., 800 (falls 50 later). Data changes 30 before each rising edge
        // (setup 30) and 40 after it (hold 40), except:
        //   rising 300: data changes 5 before (setup violation, requirement 20) and 40 after;
        //   rising 500: data changes 30 before and 8 after (hold violation, requirement 15);
        //   rising 700: data changes 3 before and 6 after (both).
        let clock: Vec<u64> = (1..=8).flat_map(|i| [i * 100, i * 100 + 50]).collect();
        let mut data: Vec<u64> = Vec::new();
        for i in 1..=8u64 {
            let c = i * 100;
            let (before, after) = match i {
                3 => (5, 40),
                5 => (30, 8),
                7 => (3, 6),
                _ => (30, 40),
            };
            data.push(c - before);
            data.push(c + after);
        }
        data.sort();
        let r = check_setup_hold(
            runs(0, false, &clock).into_iter(),
            EdgeFilter::Rising,
            runs(0, false, &data).into_iter(),
            0,
            999,
            20.0,
            15.0,
            10,
        );
        assert_eq!(r.clock_edges, 8);
        assert_eq!(r.violations.total, 3, "{r:?}");
        assert_eq!(r.passed, 5);
        let v = &r.violations.items;
        assert_eq!((v[0].clock_sample, v[0].setup, v[0].hold, v[0].setup_violated, v[0].hold_violated), (300, Some(5), Some(40), true, false));
        assert_eq!((v[1].clock_sample, v[1].setup, v[1].hold, v[1].setup_violated, v[1].hold_violated), (500, Some(30), Some(8), false, true));
        assert_eq!((v[2].clock_sample, v[2].setup, v[2].hold, v[2].setup_violated, v[2].hold_violated), (700, Some(3), Some(6), true, true));
        assert_eq!((v[0].prev_data, v[0].next_data), (Some(295), Some(340)));
        let s = r.setup.unwrap();
        assert_eq!((s.min, s.max), (3.0, 30.0));
        let h = r.hold.unwrap();
        assert_eq!((h.min, h.max), (6.0, 40.0));
        // No requirement, no violation.
        let none = check_setup_hold(runs(0, false, &clock).into_iter(), EdgeFilter::Rising, runs(0, false, &data).into_iter(), 0, 999, 0.0, 0.0, 10);
        assert_eq!((none.violations.total, none.passed), (0, 8));
    }
    #[test]
    fn data_on_the_clock_edge_breaks_hold_and_a_still_data_line_breaks_nothing() {
        // Data changes at 100, the same sample as a rising clock edge: hold 0.
        let r = check_setup_hold(runs(0, false, &[100, 120]).into_iter(), EdgeFilter::Rising, runs(0, false, &[50, 100]).into_iter(), 0, 199, 5.0, 5.0, 10);
        assert_eq!(r.violations.total, 1);
        assert_eq!((r.violations.items[0].setup, r.violations.items[0].hold), (Some(50), Some(0)));
        // Data never changes: nothing to measure, nothing violated, and the waiting list stays short.
        let clock = train(100, 20, 30);
        let still = check_setup_hold(runs(0, false, &clock).into_iter(), EdgeFilter::Any, runs(0, false, &[]).into_iter(), 0, 999, 5.0, 5.0, 10);
        assert_eq!((still.clock_edges, still.violations.total, still.passed), (30, 0, 30));
        assert!(still.setup.is_none() && still.hold.is_none());
    }
    #[test]
    fn violations_are_capped_but_counted() {
        let clock: Vec<u64> = (1..=10).flat_map(|i| [i * 100, i * 100 + 50]).collect();
        let data: Vec<u64> = (1..=10).flat_map(|i| [i * 100 - 1, i * 100 + 3]).collect();
        let r = check_setup_hold(runs(0, false, &clock).into_iter(), EdgeFilter::Rising, runs(0, false, &data).into_iter(), 0, 1099, 10.0, 10.0, 4);
        assert_eq!((r.violations.total, r.violations.items.len(), r.violations.truncated()), (10, 4, true));
    }
}
