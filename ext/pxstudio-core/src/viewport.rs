//! Pointer input on the waveform as view changes (design §5.2): wheel zoom
//! and pan, drags that pan or move a cursor, and hit tests, plus animated
//! zooms (§6.4).
//!
//! Input is coalesced here, not in TSX: each event only updates a pending
//! change under a mutex, and at most one job is queued on the core thread
//! at a time. The job takes everything pending when it runs, so a burst of
//! wheel events between two turns of the core's loop becomes one view
//! change (and one renderer wake-up, one `viewState` update).
//!
//! Positions are in points from the waveform's left edge, the unit the
//! view state's width is in.

use std::sync::Mutex;

use crate::{
    core,
    error::PxError,
    ffi::ffi,
    model::{ViewState, YLane},
    render, ycursor,
};

/// One zoom step multiplies the scale by 1.5 (pxcore's `ViewState::zoom`).
/// A mouse notch is 3 lines in the DOM's convention, so one notch is one
/// step; a touchpad zooms one step per 100 points scrolled.
const LINES_PER_STEP: f64 = 3.0;
const POINTS_PER_STEP: f64 = 100.0;
/// Ctrl/⌘ + wheel zooms a quarter as fast.
const FINE: f64 = 0.25;
/// A line of Shift + wheel pans this many points.
const POINTS_PER_LINE: f64 = 40.0;
/// How close to a cursor (points) a drag picks it up.
pub const CURSOR_HIT: f64 = 5.0;

/// A wheel event over the waveform.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Wheel {
    /// Pointer position (points).
    pub x: f64,
    /// DOM convention: positive `dy` scrolls down, positive `dx` right.
    pub dx: f64,
    pub dy: f64,
    /// `deltaMode` is `"lines"` (a mouse wheel) rather than points.
    pub lines: bool,
    /// Ctrl or ⌘ held: fine zoom.
    pub fine: bool,
    /// Shift held: pan.
    pub pan: bool,
}

/// What a wheel event asks for: zoom steps around `x`, and a pan (points).
pub fn wheel_intent(w: &Wheel) -> (f64, f64) {
    let unit = if w.lines { POINTS_PER_LINE } else { 1.0 };
    if w.pan {
        // Shift turns the vertical wheel into a horizontal one (macOS
        // reports Shift + wheel as dx already).
        let d = if w.dx != 0.0 { w.dx } else { w.dy };
        return (0.0, d * unit);
    }
    if w.dx.abs() > w.dy.abs() {
        // A sideways touchpad swipe pans.
        return (0.0, w.dx * unit);
    }
    let per = if w.lines { LINES_PER_STEP } else { POINTS_PER_STEP };
    let mut steps = -w.dy / per;
    if w.fine {
        steps *= FINE;
    }
    (steps, 0.0)
}

/// What a drag moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DragTarget {
    /// The view: the left edge (points) where the drag started.
    Pan { start_offset: i64 },
    /// Cursor `key`, picked up at `x`.
    Cursor { key: u64, start_x: f64 },
    /// Y cursor `key`, picked up at volts `start_volts`; one point of the pointer is
    /// `volts_per_point` volts, and it stays within `min..=max` (its lane's axis).
    YCursor { key: u64, start_volts: f64, volts_per_point: f64, min: f64, max: f64 },
}

/// What is under the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// The sample there.
    pub sample: f64,
    /// The cursor there, if one is within [`CURSOR_HIT`] points.
    pub cursor: Option<u64>,
    /// The Y cursor within [`CURSOR_HIT`] points of the pointer's y, and how
    /// far it is (points).
    pub y_cursor: Option<(u64, f64)>,
    /// The analog lane under the pointer's y, and the volts there (within its axis).
    pub lane: Option<(YLane, f64)>,
}

impl Hit {
    /// Whether a drag from here picks up a Y cursor rather than the time
    /// cursor: when both are in reach, the nearer wins (a tie goes to the time cursor).
    pub fn prefers_y_cursor(&self, view: &render::RenderView, x: f64) -> bool {
        let Some((_, dy)) = self.y_cursor else { return false };
        let Some(key) = self.cursor else { return true };
        let spp = view.samples_per_point.max(1e-12);
        let dx = view
            .cursors
            .iter()
            .find(|&&(k, _)| k == key)
            .map_or(f64::INFINITY, |&(_, s)| ((s as f64 - view.offset_samples) / spp - x).abs());
        dy < dx
    }
}

impl YLane {
    /// The rows (points) the channel's range spans: the lane less the 10% pad
    /// the renderer leaves at both ends (`analog_lane` in `ext/pxstudio-wave`),
    /// as `(high, low)`: where the axis' maximum and minimum are.
    fn rows(&self) -> (f64, f64) {
        let pad = (self.height * 0.1).round().max(1.0);
        (self.top + pad, self.top + self.height - pad - 1.0)
    }

    /// Whether the lane covers row `y`.
    pub fn covers(&self, y: f64) -> bool {
        y >= self.top && y < self.top + self.height
    }

    /// The row of `volts` (not limited to the lane).
    pub fn y_of(&self, volts: f64) -> f64 {
        let (hi, lo) = self.rows();
        let span = self.max - self.min;
        if !(span > 0.0) {
            return lo;
        }
        lo - (volts - self.min) / span * (lo - hi)
    }

    /// The volts at row `y` (not limited to the lane).
    pub fn volts_at(&self, y: f64) -> f64 {
        let (hi, lo) = self.rows();
        let rows = lo - hi;
        if !(rows > 0.0) {
            return self.min;
        }
        self.min + (lo - y) / rows * (self.max - self.min)
    }

    /// Volts for one row of pointer movement (positive).
    pub fn volts_per_point(&self) -> f64 {
        let (hi, lo) = self.rows();
        if lo > hi { (self.max - self.min) / (lo - hi) } else { 0.0 }
    }
}

/// The cursor nearest `x` within [`CURSOR_HIT`] points, and the sample at `x`.
pub fn hit_test(view: &render::RenderView, x: f64) -> Hit {
    hit_test_at(view, x, None, &[])
}

/// [`hit_test`] with the pointer's row `y`: also the Y cursor within
/// [`CURSOR_HIT`] points of it and the analog lane under it (`lanes` as TSX
/// draws them now).
pub fn hit_test_at(view: &render::RenderView, x: f64, y: Option<f64>, lanes: &[YLane]) -> Hit {
    let spp = view.samples_per_point.max(1e-12);
    let sample = (view.offset_samples + x * spp).max(0.0);
    let cursor = view
        .cursors
        .iter()
        .map(|&(key, s)| (key, ((s as f64 - view.offset_samples) / spp - x).abs()))
        .filter(|&(_, d)| d <= CURSOR_HIT)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(key, _)| key);
    let Some(y) = y.filter(|y| y.is_finite()) else {
        return Hit { sample, cursor, y_cursor: None, lane: None };
    };
    let y_cursor = view
        .y_cursors
        .iter()
        .filter_map(|&(key, channel, volts)| {
            let lane = lanes.iter().find(|l| l.channel == channel)?;
            // A cursor only reaches inside its own lane.
            (lane.covers(y)).then(|| (key, (lane.y_of(volts) - y).abs()))
        })
        .filter(|&(_, d)| d <= CURSOR_HIT)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    // In the lane's pads (beyond its range) the volts stop at the range's ends, where the
    // renderer can still draw a cursor.
    let lane = lanes.iter().find(|l| l.covers(y)).map(|l| (*l, l.volts_at(y).clamp(l.min, l.max)));
    Hit { sample, cursor, y_cursor, lane }
}

#[derive(Default)]
struct Pending {
    zoom_steps: f64,
    anchor: f64,
    pan: f64,
    /// Fraction of a point left from earlier pans.
    pan_rest: f64,
    drag: Option<DragTarget>,
    /// The drag's latest translation (points: right, down), not yet applied.
    drag_d: Option<(f64, f64)>,
    in_flight: bool,
}

static PENDING: Mutex<Pending> = Mutex::new(Pending {
    zoom_steps: 0.0,
    anchor: 0.0,
    pan: 0.0,
    pan_rest: 0.0,
    drag: None,
    drag_d: None,
    in_flight: false,
});

fn schedule(p: &mut Pending) {
    if p.in_flight {
        return;
    }
    p.in_flight = true;
    // Posted at once; nothing awaits the answer.
    drop(core::call(apply_pending));
}

/// Runs on the core thread: applies everything pending, until nothing is.
fn apply_pending() {
    loop {
        let (steps, anchor, pan, drag) = {
            let mut p = PENDING.lock().unwrap();
            let pan = p.pan + p.pan_rest;
            let whole = pan.trunc();
            p.pan_rest = pan - whole;
            let drag = p.drag_d.take().and_then(|d| p.drag.map(|t| (t, d)));
            let job = (p.zoom_steps, p.anchor, whole, drag);
            p.zoom_steps = 0.0;
            p.pan = 0.0;
            if job.0 == 0.0 && job.2 == 0.0 && job.3.is_none() {
                p.in_flight = false;
                return;
            }
            job
        };
        if steps != 0.0 {
            ffi::view_zoom(steps, anchor.clamp(0.0, 1.0e6).round() as i32);
        }
        if pan != 0.0 {
            let v = ffi::view_state();
            let _ = ffi::view_set_scale_offset(v.scale, v.offset + pan as i64);
        }
        match drag {
            Some((DragTarget::Pan { start_offset }, (dx, _))) => {
                let v = ffi::view_state();
                let _ = ffi::view_set_scale_offset(v.scale, start_offset - dx.round() as i64);
            }
            Some((DragTarget::Cursor { key, start_x }, (dx, _))) => {
                let v = ffi::view_state();
                let sample = (v.offset_samples + (start_x + dx) * v.samples_per_pixel).max(0.0);
                let _ = ffi::move_cursor(key, sample.round() as u64);
            }
            Some((DragTarget::YCursor { key, start_volts, volts_per_point, min, max }, (_, dy))) => {
                // Down is lower: the level follows the pointer one point for one point.
                let volts = y_drag_volts(start_volts, dy, volts_per_point, min, max);
                if ycursor::move_to(key, volts) {
                    ycursor::notify();
                }
            }
            None => {}
        }
    }
}

/// Where a Y cursor picked up at `start_volts` is when the pointer is `dy` points
/// lower: one point is `volts_per_point`, and it stays within `min..=max`.
pub fn y_drag_volts(start_volts: f64, dy: f64, volts_per_point: f64, min: f64, max: f64) -> f64 {
    (start_volts - dy * volts_per_point).clamp(min, max)
}

/// Takes a wheel event (any thread; returns at once).
pub fn wheel(w: Wheel) {
    let (steps, pan) = wheel_intent(&w);
    let mut p = PENDING.lock().unwrap();
    p.zoom_steps += steps;
    if steps != 0.0 {
        p.anchor = w.x;
    }
    p.pan += pan;
    schedule(&mut p);
}

/// Starts a drag at `x`: picks up the cursor there, else pans.
pub fn drag_start(x: f64) -> Option<DragTarget> {
    drag_start_at(x, None, &[])
}

/// [`drag_start`] with the pointer's row `y` and the analog `lanes`: a Y
/// cursor within [`CURSOR_HIT`] points of `y` (nearer than any time cursor) is
/// picked up and moves with the pointer's vertical movement, 1:1.
pub fn drag_start_at(x: f64, y: Option<f64>, lanes: &[YLane]) -> Option<DragTarget> {
    let view = render::view()?;
    let hit = hit_test_at(&view, x, y, lanes);
    let y_target = hit.prefers_y_cursor(&view, x).then(|| hit.y_cursor).flatten().and_then(|(key, _)| {
        let (_, channel, volts) = *view.y_cursors.iter().find(|c| c.0 == key)?;
        let lane = lanes.iter().find(|l| l.channel == channel)?;
        Some(DragTarget::YCursor {
            key,
            start_volts: volts,
            volts_per_point: lane.volts_per_point(),
            min: lane.min,
            max: lane.max,
        })
    });
    let target = match (y_target, hit.cursor) {
        (Some(t), _) => t,
        (None, Some(key)) => DragTarget::Cursor { key, start_x: x },
        (None, None) => DragTarget::Pan {
            start_offset: (view.offset_samples / view.samples_per_point.max(1e-12)).round() as i64,
        },
    };
    let mut p = PENDING.lock().unwrap();
    p.drag = Some(target);
    p.drag_d = None;
    Some(target)
}

/// Moves the drag to `dx` points from where it started (any thread).
pub fn drag_move(dx: f64) {
    drag_move_by(dx, 0.0);
}

/// Moves the drag to `dx` points right and `dy` points down from where it started.
pub fn drag_move_by(dx: f64, dy: f64) {
    let mut p = PENDING.lock().unwrap();
    if p.drag.is_none() || !dx.is_finite() || !dy.is_finite() {
        return;
    }
    p.drag_d = Some((dx, dy));
    schedule(&mut p);
}

/// Ends the drag (after its last move is applied).
pub fn drag_end() {
    let mut p = PENDING.lock().unwrap();
    if p.drag_d.is_none() {
        p.drag = None;
    } else {
        // The queued job applies the last move; the target goes with the
        // next drag_start.
        schedule(&mut p);
    }
}

/// Changes the view with `f` on the core thread, animating the displayed
/// window from where it is to the result; the new view state and the value
/// the renderer's `viewMix` must move to (`None`: nothing to animate).
pub async fn animate(
    f: impl FnOnce() -> Result<(), cxx::Exception> + Send + 'static,
) -> Result<(ViewState, Option<f32>), PxError> {
    core::try_call(move || {
        render::hold_for_transition();
        let result = f();
        let toward = render::begin_transition();
        result.map_err(PxError::from)?;
        Ok((ffi::view_state().into(), toward))
    })
    .await
}

/// Fits the capture, animated.
pub async fn zoom_fit_animated() -> Result<(ViewState, Option<f32>), PxError> {
    animate(|| {
        ffi::view_fit();
        Ok(())
    })
    .await
}

/// Zooms by `steps` around `anchor` (centre: `None`), animated.
pub async fn zoom_animated(steps: f64, anchor: Option<i32>) -> Result<(ViewState, Option<f32>), PxError> {
    if !steps.is_finite() {
        return Err(PxError::invalid("`steps` must be a number"));
    }
    animate(move || {
        ffi::view_zoom(steps, anchor.unwrap_or(-1));
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_maps_notches_touchpads_and_modifiers() {
        let notch = Wheel { dy: -3.0, lines: true, ..Default::default() };
        assert_eq!(wheel_intent(&notch), (1.0, 0.0));
        let pad = Wheel { dy: 50.0, ..Default::default() };
        assert_eq!(wheel_intent(&pad), (-0.5, 0.0));
        let fine = Wheel { dy: -3.0, lines: true, fine: true, ..Default::default() };
        assert_eq!(wheel_intent(&fine), (0.25, 0.0));
        let shift = Wheel { dy: 2.0, lines: true, pan: true, ..Default::default() };
        assert_eq!(wheel_intent(&shift), (0.0, 80.0));
        let swipe = Wheel { dx: 12.0, dy: 1.0, ..Default::default() };
        assert_eq!(wheel_intent(&swipe), (0.0, 12.0));
    }

    #[test]
    fn hit_test_finds_the_nearest_cursor_in_reach() {
        let view = render::RenderView {
            width: 1000.0,
            samples_per_point: 10.0,
            offset_samples: 1000.0,
            cursors: vec![(1, 2000), (2, 2030)],
            y_cursors: vec![],
            trigger: None,
        };
        // Cursor 1 at x = 100, cursor 2 at x = 103.
        assert_eq!(hit_test(&view, 99.0).cursor, Some(1));
        assert_eq!(hit_test(&view, 104.0).cursor, Some(2));
        assert_eq!(hit_test(&view, 200.0).cursor, None);
        assert_eq!(hit_test(&view, 50.0).sample, 1500.0);
    }

    fn lane(channel: i32, top: f64) -> YLane {
        // Pad 10: the axis' maximum is at row top + 10, its minimum at top + 89.
        YLane { channel, top, height: 100.0, min: -2.5, max: 2.5 }
    }

    #[test]
    fn a_lane_maps_volts_to_rows_as_the_renderer_does() {
        let l = lane(0, 24.0);
        assert_eq!(l.y_of(2.5), 34.0);
        assert_eq!(l.y_of(-2.5), 113.0);
        assert_eq!(l.y_of(0.0), 73.5);
        assert!((l.volts_at(34.0) - 2.5).abs() < 1e-12);
        assert!((l.volts_at(113.0) + 2.5).abs() < 1e-12);
        for v in [-1.7, 0.0, 0.3, 2.2] {
            assert!((l.volts_at(l.y_of(v)) - v).abs() < 1e-12);
        }
        assert!((l.volts_per_point() - 5.0 / 79.0).abs() < 1e-12);
        assert!(l.covers(24.0) && l.covers(123.9) && !l.covers(124.0) && !l.covers(23.9));
        // A lane too small for its pad has no scale.
        let flat = YLane { channel: 0, top: 0.0, height: 2.0, min: 0.0, max: 1.0 };
        assert_eq!(flat.volts_per_point(), 0.0);
    }

    #[test]
    fn hit_test_finds_the_y_cursor_in_reach_inside_its_lane() {
        let lanes = [lane(0, 24.0), lane(1, 124.0)];
        let view = render::RenderView {
            width: 1000.0,
            samples_per_point: 10.0,
            offset_samples: 0.0,
            cursors: vec![],
            // Channel 0 at 1 V (row 24 + ...), channel 1 at 0 V.
            y_cursors: vec![(5, 0, 1.0), (6, 1, 0.0)],
            trigger: None,
        };
        let row0 = lanes[0].y_of(1.0);
        let hit = hit_test_at(&view, 10.0, Some(row0 + 3.0), &lanes);
        assert_eq!(hit.y_cursor.map(|c| c.0), Some(5));
        assert_eq!(hit.lane.map(|l| l.0.channel), Some(0));
        assert!((hit.lane.unwrap().1 - lanes[0].volts_at(row0 + 3.0)).abs() < 1e-12);
        // Out of reach, or in another lane than the cursor's.
        assert_eq!(hit_test_at(&view, 10.0, Some(row0 + 8.0), &lanes).y_cursor, None);
        let other = lanes[1].y_of(1.0);
        assert_eq!(hit_test_at(&view, 10.0, Some(other), &lanes).y_cursor, None);
        // Over channel 1's own level.
        let own = lanes[1].y_of(0.0);
        assert_eq!(hit_test_at(&view, 10.0, Some(own), &lanes).y_cursor.map(|c| c.0), Some(6));
        // No y, no lanes, or a row below every lane: the time hit alone.
        assert_eq!(hit_test_at(&view, 10.0, None, &lanes).y_cursor, None);
        assert_eq!(hit_test_at(&view, 10.0, Some(row0), &[]).lane, None);
        assert_eq!(hit_test_at(&view, 10.0, Some(400.0), &lanes).lane, None);
        assert_eq!(hit_test(&view, 10.0).y_cursor, None);
        // In the lane's top pad the volts stop at the axis' maximum.
        assert_eq!(hit_test_at(&view, 10.0, Some(26.0), &lanes).lane.map(|l| l.1), Some(2.5));
        assert_eq!(hit_test_at(&view, 10.0, Some(122.0), &lanes).lane.map(|l| l.1), Some(-2.5));
    }

    #[test]
    fn the_nearer_of_a_time_and_a_y_cursor_is_picked_up() {
        let lanes = [lane(0, 24.0)];
        let view = render::RenderView {
            width: 1000.0,
            samples_per_point: 10.0,
            offset_samples: 0.0,
            cursors: vec![(1, 1000)],
            y_cursors: vec![(5, 0, 1.0)],
            trigger: None,
        };
        let row = lanes[0].y_of(1.0);
        // x 100 is the time cursor: at its crossing with the level, equal distances go to it.
        let both = hit_test_at(&view, 100.0, Some(row), &lanes);
        assert_eq!((both.cursor, both.y_cursor.map(|c| c.0)), (Some(1), Some(5)));
        assert!(!both.prefers_y_cursor(&view, 100.0));
        // Away from the time cursor (4 points) and on the level: the Y cursor.
        let near_y = hit_test_at(&view, 104.0, Some(row), &lanes);
        assert!(near_y.prefers_y_cursor(&view, 104.0));
        // Near the time cursor and 4 points off the level: the time cursor.
        let near_x = hit_test_at(&view, 100.5, Some(row + 4.0), &lanes);
        assert!(!near_x.prefers_y_cursor(&view, 100.5));
        // Only a Y cursor in reach: it.
        let only_y = hit_test_at(&view, 500.0, Some(row + 2.0), &lanes);
        assert!(only_y.prefers_y_cursor(&view, 500.0));
        // None in reach: nothing to prefer.
        let none = hit_test_at(&view, 500.0, Some(row + 30.0), &lanes);
        assert!(!none.prefers_y_cursor(&view, 500.0));
    }

    #[test]
    fn a_y_drag_follows_the_pointer_one_to_one_within_the_axis() {
        let l = lane(0, 24.0);
        let vpp = l.volts_per_point();
        let start = 1.0;
        // The pointer moves 10 points down: the level moves 10 rows down.
        let v = y_drag_volts(start, 10.0, vpp, l.min, l.max);
        assert!((l.y_of(v) - l.y_of(start) - 10.0).abs() < 1e-9);
        // Up is higher, and the level stops at the axis' ends.
        assert!(y_drag_volts(start, -10.0, vpp, l.min, l.max) > start);
        assert_eq!(y_drag_volts(start, -1000.0, vpp, l.min, l.max), 2.5);
        assert_eq!(y_drag_volts(start, 1000.0, vpp, l.min, l.max), -2.5);
    }

    #[test]
    fn a_fit_glides_geometrically() {
        let a = render::Window { offset_samples: 0.0, samples_per_point: 1.0 };
        let b = render::Window { offset_samples: 0.0, samples_per_point: 100.0 };
        let mid = a.lerp(b, 0.5, 100.0);
        assert!((mid.samples_per_point - 10.0).abs() < 1e-9);
        let end = a.lerp(b, 1.0, 100.0);
        assert!((end.samples_per_point - 100.0).abs() < 1e-9 && end.offset_samples.abs() < 1e-6);
        assert_eq!(a.lerp(b, 0.0, 100.0), a);
    }
}
