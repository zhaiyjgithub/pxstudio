//! The time ruler: where its ticks go and how they read.

/// Major ticks are at least this far apart (points).
pub const MIN_MAJOR_POINTS: f64 = 90.0;
/// Minor ticks per major division.
pub const MINORS: u32 = 5;

/// The time between major ticks: the smallest 1, 2 or 5 × 10^k seconds that
/// spans at least [`MIN_MAJOR_POINTS`] at `seconds_per_point`.
pub fn major_step(seconds_per_point: f64) -> f64 {
    let want = (MIN_MAJOR_POINTS * seconds_per_point).max(1e-15);
    let decade = 10f64.powf(want.log10().floor());
    for m in [1.0, 2.0, 5.0, 10.0] {
        if m * decade >= want * (1.0 - 1e-9) {
            return m * decade;
        }
    }
    10.0 * decade
}

/// `seconds` as the ruler shows it, with as many decimals as `step` needs:
/// `0`, `1.5 ms`, `250 ns`, `2 s`.
pub fn format_time(seconds: f64, step: f64) -> String {
    if seconds == 0.0 {
        return "0".into();
    }
    let units = [(1.0, "s"), (1e-3, "ms"), (1e-6, "µs"), (1e-9, "ns"), (1e-12, "ps")];
    let mag = step.abs().max(1e-15);
    // The largest unit the step is at least a tenth of: 0.5 ms steps read
    // in ms (1.5 ms), 50 µs steps in µs.
    let (scale, unit) = units.iter().copied().find(|(s, _)| mag >= *s * 0.1 * (1.0 - 1e-9)).unwrap_or((1e-12, "ps"));
    let in_unit = step / scale;
    // Decimals the step needs in this unit (a step of 0.5 ms shows 1).
    let mut decimals = 0usize;
    let mut v = in_unit;
    while decimals < 3 && (v - v.round()).abs() > 1e-6 {
        v *= 10.0;
        decimals += 1;
    }
    // A real minus sign, so negative times (before the trigger) align with the app's numbers.
    let text = format!("{:.*} {}", decimals, (seconds / scale).abs(), unit);
    if seconds < 0.0 && !text.starts_with("0 ") { format!("−{text}") } else { text }
}

/// The major ticks of a view: `(time, x in points)` for every multiple of
/// `step` between the left and right edges.
pub fn major_ticks(offset_seconds: f64, seconds_per_point: f64, width: f64, step: f64) -> Vec<(f64, f64)> {
    if !(step > 0.0) || !(seconds_per_point > 0.0) {
        return Vec::new();
    }
    let first = (offset_seconds / step).floor() as i64;
    let last = ((offset_seconds + width * seconds_per_point) / step).ceil() as i64;
    (first..=last.min(first + 10_000))
        .map(|k| {
            let t = k as f64 * step;
            (t, (t - offset_seconds) / seconds_per_point)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_1_2_5() {
        assert_eq!(major_step(1e-6), 1e-4); // 90 µs wanted → 100 µs
        assert!((major_step(2e-6) - 2e-4).abs() < 1e-15);
        assert!((major_step(5e-9) - 5e-7).abs() < 1e-20);
    }

    #[test]
    fn times_read_in_their_unit() {
        assert_eq!(format_time(0.0, 1e-3), "0");
        assert_eq!(format_time(1.5e-3, 5e-4), "1.5 ms");
        assert_eq!(format_time(2e-3, 1e-3), "2 ms");
        assert_eq!(format_time(2.5e-7, 5e-8), "250 ns");
        assert_eq!(format_time(3.0, 1.0), "3 s");
    }

    #[test]
    fn negative_times_use_a_minus_sign() {
        assert_eq!(format_time(-1.5e-3, 5e-4), "−1.5 ms");
        assert_eq!(format_time(-2e-7, 5e-8), "−200 ns");
    }

    #[test]
    fn ticks_relative_to_an_origin_keep_their_steps() {
        // A view starting 250 µs after sample 0 with the origin at 250 µs: the left edge is 0.
        let ticks = major_ticks(0.00025 - 0.00025, 1e-6, 300.0, 1e-4);
        assert_eq!(ticks[0], (0.0, 0.0));
        // A view starting before the origin reads negative times.
        let ticks = major_ticks(-0.00015, 1e-6, 300.0, 1e-4);
        assert!(ticks.iter().any(|t| (t.0 + 1e-4).abs() < 1e-12 && (t.1 - 50.0).abs() < 1e-6), "{ticks:?}");
        assert!(ticks.iter().any(|t| t.0 == 0.0 && (t.1 - 150.0).abs() < 1e-6));
    }

    #[test]
    fn ticks_cover_the_view() {
        let ticks = major_ticks(0.00015, 1e-6, 1000.0, 1e-4);
        assert_eq!(ticks.first().unwrap().0, 1e-4);
        assert!(ticks.last().unwrap().1 >= 1000.0);
        assert!((ticks[1].1 - 50.0).abs() < 1e-6);
    }
}
