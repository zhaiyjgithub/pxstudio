//! What the analyses share: summary statistics, a capped result list and the
//! segments (stretches of one level) a run iterator is turned into.
use super::data::Run;
/// Count, extremes, mean and (population) standard deviation of a series.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Summary {
    pub count: u64,
    pub min: f64,
    pub max: f64,
    pub mean: f64,
    pub std: f64,
}
/// Welford's running mean and variance: one pass, O(1) memory.
#[derive(Debug, Clone, Default)]
pub struct Welford {
    n: u64,
    mean: f64,
    m2: f64,
    min: f64,
    max: f64,
}
impl Welford {
    pub fn push(&mut self, x: f64) {
        self.n += 1;
        if self.n == 1 {
            self.min = x;
            self.max = x;
        } else {
            self.min = self.min.min(x);
            self.max = self.max.max(x);
        }
        let d = x - self.mean;
        self.mean += d / self.n as f64;
        self.m2 += d * (x - self.mean);
    }
    pub fn count(&self) -> u64 {
        self.n
    }
    pub fn summary(&self) -> Option<Summary> {
        (self.n > 0).then(|| Summary {
            count: self.n,
            min: self.min,
            max: self.max,
            mean: self.mean,
            std: (self.m2 / self.n as f64).sqrt(),
        })
    }
}
/// A list that keeps the first `limit` items and counts all of them.
#[derive(Debug, Clone, PartialEq)]
pub struct Capped<T> {
    /// Every item found, kept or not.
    pub total: u64,
    pub items: Vec<T>,
    limit: usize,
}
impl<T> Capped<T> {
    pub fn new(limit: usize) -> Self {
        Self { total: 0, items: Vec::new(), limit }
    }
    pub fn push(&mut self, item: T) {
        self.total += 1;
        if self.items.len() < self.limit {
            self.items.push(item);
        }
    }
    /// More items were found than are kept.
    pub fn truncated(&self) -> bool {
        self.total > self.items.len() as u64
    }
}
/// Which way an edge goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Rising,
    Falling,
}
impl Edge {
    pub fn name(self) -> &'static str {
        match self {
            Edge::Rising => "rising",
            Edge::Falling => "falling",
        }
    }
}
/// Which edges a measurement takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeFilter {
    Rising,
    Falling,
    Any,
}
impl EdgeFilter {
    /// Whether an edge to `level` (true: rising) passes.
    pub fn matches(self, level: bool) -> bool {
        match self {
            EdgeFilter::Rising => level,
            EdgeFilter::Falling => !level,
            EdgeFilter::Any => true,
        }
    }
}
/// A stretch of one level. `start` is the sample where it begins (an edge,
/// unless `open_start`); it covers `len` samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment {
    pub start: u64,
    pub len: u64,
    pub level: bool,
    /// It begins at the range's start, so its true start is unknown.
    pub open_start: bool,
    /// It lasts to the range's end, so its true end is unknown.
    pub open_end: bool,
}
impl Segment {
    /// Both ends are edges: its length is a pulse width.
    pub fn complete(&self) -> bool {
        !self.open_start && !self.open_end
    }
}
/// The segments of a range from its runs. The first run is the level at `start`;
/// each later run is an edge, in time order, at most at `end` (inclusive).
pub struct Segments<I> {
    runs: I,
    end_excl: u64,
    cur: Option<(u64, bool, bool)>,
    started: bool,
    done: bool,
    start: u64,
}
pub fn segments<I: Iterator<Item = Run>>(runs: I, start: u64, end: u64) -> Segments<I> {
    Segments { runs, end_excl: end.saturating_add(1), cur: None, started: false, done: false, start }
}
impl<I: Iterator<Item = Run>> Iterator for Segments<I> {
    type Item = Segment;
    fn next(&mut self) -> Option<Segment> {
        if self.done {
            return None;
        }
        if !self.started {
            self.started = true;
            match self.runs.next() {
                Some(first) => self.cur = Some((self.start, first.level, true)),
                None => {
                    self.done = true;
                    return None;
                }
            }
        }
        let (cs, cl, open_start) = self.cur?;
        loop {
            match self.runs.next() {
                Some(r) if r.sample >= self.end_excl => break,
                // Not an edge after the current start: not a transition, skipped.
                Some(r) if r.sample <= cs || r.level == cl => continue,
                Some(r) => {
                    self.cur = Some((r.sample, r.level, false));
                    return Some(Segment { start: cs, len: r.sample - cs, level: cl, open_start, open_end: false });
                }
                None => break,
            }
        }
        self.done = true;
        Some(Segment { start: cs, len: self.end_excl.saturating_sub(cs), level: cl, open_start, open_end: true })
    }
}
/// The edges of a range from its runs: all but the first run (the starting
/// level), within `(start, end]`.
pub fn edges<I: Iterator<Item = Run>>(runs: I, start: u64, end: u64) -> impl Iterator<Item = Run> {
    runs.skip(1).filter(move |r| r.sample > start && r.sample <= end)
}
/// Samples to nanoseconds.
pub fn ns(samples: f64, rate: f64) -> f64 {
    samples * 1e9 / rate
}
#[cfg(test)]
pub mod testing {
    use super::*;
    /// The runs of a signal that starts at `level` at sample `start` and has an edge at each `edges` sample.
    pub fn runs(start: u64, level: bool, edges: &[u64]) -> Vec<Run> {
        let mut out = vec![Run { sample: start, level }];
        let mut l = level;
        for &e in edges {
            l = !l;
            out.push(Run { sample: e, level: l });
        }
        out
    }
}
#[cfg(test)]
mod tests {
    use super::{testing::runs, *};
    #[test]
    fn welford_matches_the_definition() {
        let mut w = Welford::default();
        assert!(w.summary().is_none());
        for x in [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0] {
            w.push(x);
        }
        let s = w.summary().unwrap();
        assert_eq!((s.count, s.min, s.max, s.mean, s.std), (8, 2.0, 9.0, 5.0, 2.0));
    }
    #[test]
    fn capped_counts_everything() {
        let mut c = Capped::new(2);
        for i in 0..5 {
            c.push(i);
        }
        assert_eq!((c.total, c.items.clone(), c.truncated()), (5, vec![0, 1], true));
    }
    #[test]
    fn segments_cover_the_range() {
        let s: Vec<_> = segments(runs(10, false, &[20, 25, 40]).into_iter(), 10, 49).collect();
        assert_eq!(s.len(), 4);
        assert_eq!((s[0].start, s[0].len, s[0].level, s[0].open_start, s[0].open_end), (10, 10, false, true, false));
        assert_eq!((s[1].start, s[1].len, s[1].level, s[1].complete()), (20, 5, true, true));
        assert_eq!((s[2].start, s[2].len, s[2].level), (25, 15, false));
        assert_eq!((s[3].start, s[3].len, s[3].level, s[3].open_end), (40, 10, true, true));
        assert_eq!(s.iter().map(|x| x.len).sum::<u64>(), 40);
    }
    #[test]
    fn segments_of_a_flat_signal_and_of_nothing() {
        let s: Vec<_> = segments(runs(0, true, &[]).into_iter(), 0, 99).collect();
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].len, s[0].open_start, s[0].open_end), (100, true, true));
        assert_eq!(segments(std::iter::empty(), 0, 99).count(), 0);
    }
    #[test]
    fn segments_ignore_edges_past_the_end() {
        let s: Vec<_> = segments(runs(0, false, &[5, 100, 200]).into_iter(), 0, 99).collect();
        assert_eq!(s.iter().map(|x| x.len).collect::<Vec<_>>(), vec![5, 95]);
    }
    #[test]
    fn edges_skip_the_starting_level() {
        let e: Vec<u64> = edges(runs(0, false, &[5, 9]).into_iter(), 0, 8).map(|r| r.sample).collect();
        assert_eq!(e, vec![5]);
    }
}
