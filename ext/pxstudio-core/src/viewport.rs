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
    model::ViewState,
    render,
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
}

/// What is under the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// The sample there.
    pub sample: f64,
    /// The cursor there, if one is within [`CURSOR_HIT`] points.
    pub cursor: Option<u64>,
}

/// The cursor nearest `x` within [`CURSOR_HIT`] points, and the sample at `x`.
pub fn hit_test(view: &render::RenderView, x: f64) -> Hit {
    let spp = view.samples_per_point.max(1e-12);
    let sample = (view.offset_samples + x * spp).max(0.0);
    let cursor = view
        .cursors
        .iter()
        .map(|&(key, s)| (key, ((s as f64 - view.offset_samples) / spp - x).abs()))
        .filter(|&(_, d)| d <= CURSOR_HIT)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(key, _)| key);
    Hit { sample, cursor }
}

#[derive(Default)]
struct Pending {
    zoom_steps: f64,
    anchor: f64,
    pan: f64,
    /// Fraction of a point left from earlier pans.
    pan_rest: f64,
    drag: Option<DragTarget>,
    /// The drag's latest translation (points), not yet applied.
    drag_dx: Option<f64>,
    in_flight: bool,
}

static PENDING: Mutex<Pending> = Mutex::new(Pending {
    zoom_steps: 0.0,
    anchor: 0.0,
    pan: 0.0,
    pan_rest: 0.0,
    drag: None,
    drag_dx: None,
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
            let drag = p.drag_dx.take().and_then(|dx| p.drag.map(|t| (t, dx)));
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
            Some((DragTarget::Pan { start_offset }, dx)) => {
                let v = ffi::view_state();
                let _ = ffi::view_set_scale_offset(v.scale, start_offset - dx.round() as i64);
            }
            Some((DragTarget::Cursor { key, start_x }, dx)) => {
                let v = ffi::view_state();
                let sample = (v.offset_samples + (start_x + dx) * v.samples_per_pixel).max(0.0);
                let _ = ffi::move_cursor(key, sample.round() as u64);
            }
            None => {}
        }
    }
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
    let view = render::view()?;
    let target = match hit_test(&view, x).cursor {
        Some(key) => DragTarget::Cursor { key, start_x: x },
        None => DragTarget::Pan {
            start_offset: (view.offset_samples / view.samples_per_point.max(1e-12)).round() as i64,
        },
    };
    let mut p = PENDING.lock().unwrap();
    p.drag = Some(target);
    p.drag_dx = None;
    Some(target)
}

/// Moves the drag to `dx` points from where it started (any thread).
pub fn drag_move(dx: f64) {
    let mut p = PENDING.lock().unwrap();
    if p.drag.is_none() || !dx.is_finite() {
        return;
    }
    p.drag_dx = Some(dx);
    schedule(&mut p);
}

/// Ends the drag (after its last move is applied).
pub fn drag_end() {
    let mut p = PENDING.lock().unwrap();
    if p.drag_dx.is_none() {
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
            trigger: None,
        };
        // Cursor 1 at x = 100, cursor 2 at x = 103.
        assert_eq!(hit_test(&view, 99.0).cursor, Some(1));
        assert_eq!(hit_test(&view, 104.0).cursor, Some(2));
        assert_eq!(hit_test(&view, 200.0).cursor, None);
        assert_eq!(hit_test(&view, 50.0).sample, 1500.0);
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
