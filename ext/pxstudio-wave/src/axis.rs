//! An analog lane's value axis: where its ticks go and how they read.

/// The tick values (volts) in `[min, max]` at a 1, 2 or 5 × 10^k step that
/// gives about `count` ticks, and the step.
pub fn ticks(min: f64, max: f64, count: usize) -> (Vec<f64>, f64) {
    let span = max - min;
    if !(span > 0.0) || !span.is_finite() || count == 0 {
        return (Vec::new(), 0.0);
    }
    let want = span / count as f64;
    let decade = 10f64.powf(want.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|m| m * decade)
        .find(|s| *s >= want * (1.0 - 1e-9))
        .unwrap_or(10.0 * decade);
    let first = (min / step).ceil() as i64;
    let last = (max / step + 1e-9).floor() as i64;
    ((first..=last).map(|k| k as f64 * step).collect(), step)
}

/// `volts` as the axis shows it, with as many decimals as `step` needs:
/// `0 V`, `500 mV`, `-2 V`, `2.5 mV`.
pub fn format_volts(volts: f64, step: f64) -> String {
    let (scale, unit) = if step >= 1.0 - 1e-9 {
        (1.0, "V")
    } else if step >= 1e-4 - 1e-13 {
        (1e-3, "mV")
    } else {
        (1e-6, "µV")
    };
    let in_unit = step / scale;
    let mut decimals = 0usize;
    let mut v = in_unit;
    while decimals < 3 && (v - v.round()).abs() > 1e-6 {
        v *= 10.0;
        decimals += 1;
    }
    let value = volts / scale;
    // No "-0".
    let value = if value.abs() < 0.5 * 10f64.powi(-(decimals as i32)) { 0.0 } else { value };
    format!("{:.*} {}", decimals, value, unit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_are_round_numbers_inside_the_range() {
        let (t, step) = ticks(-2.5, 2.5, 4);
        assert_eq!(step, 2.0);
        assert_eq!(t, vec![-2.0, 0.0, 2.0]);
        let (t, step) = ticks(-0.1, 0.4, 5);
        assert!((step - 0.1).abs() < 1e-12);
        assert_eq!(t.len(), 6);
        assert!(ticks(1.0, 1.0, 4).0.is_empty());
    }

    #[test]
    fn volts_read_with_the_decimals_the_step_needs() {
        assert_eq!(format_volts(0.0, 2.0), "0 V");
        assert_eq!(format_volts(-2.0, 2.0), "-2 V");
        assert_eq!(format_volts(0.3, 0.1), "300 mV");
        assert_eq!(format_volts(0.0025, 0.0005), "2.5 mV");
        assert_eq!(format_volts(-1e-12, 0.1), "0 mV");
    }
}
