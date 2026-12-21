//! The Lissajous view (`view: "xy"`): one channel against another in a square
//! centred in the view, after PXTOOL's `LissajousTrace`: a bordered square, a
//! 10 x 10 grid, the caption, and the samples as points (`x` along the bottom,
//! `y` up the side, both 0 to 255). Each point is a pixel dot, joined to the
//! previous new one by a staircase of rectangles, so a loop reads as a line
//! however few points the core sends and a noisy capture cannot flood the GPU.
use std::collections::HashSet;

use crate::{
    scene::{Align, Input, Label, LaneCache, Scene, TEXT_POINTS, push},
    source::{Busy, Source, XyPoints},
};

/// Grid divisions on each axis (PXTOOL's `DIV_NUM`).
pub const DIVISIONS: u32 = 10;
/// The gap between the view's edge and the square, in points.
pub const MARGIN: f32 = 10.0;
/// Most points one frame asks the core for.
pub const MAX_POINTS: u32 = 100_000;
/// Most rectangles the points and their joins may add to a frame.
pub const RECT_BUDGET: usize = 50_000;
/// The caption.
pub const CAPTION: &str = "Lissajous Figure";

/// The square: left, top and side in pixels (side 0: the view is too small).
pub fn square(width: u32, height: u32, scale: f32) -> (f32, f32, f32) {
    let margin = (MARGIN * scale).round();
    let side = (width.min(height) as f32 - 2.0 * margin).floor();
    if side < 10.0 {
        return (0.0, 0.0, 0.0);
    }
    (((width as f32 - side) / 2.0).floor(), ((height as f32 - side) / 2.0).floor(), side)
}

/// A point's pixel inside the square (left/top of its dot).
fn pixel(p: (u8, u8), left: f32, top: f32, side: f32, dot: f32) -> (i32, i32) {
    let span = side - dot;
    let x = left + (p.0 as f32 / 255.0 * span).round();
    let y = top + ((255 - p.1) as f32 / 255.0 * span).round();
    (x as i32, y as i32)
}

/// Rectangles from `a` to `b`, stepping one pixel along the longer axis and
/// merging the steps that share the other coordinate into one rectangle.
/// Returns how many it added.
fn join(rects: &mut Vec<crate::scene::Rect>, a: (i32, i32), b: (i32, i32), dot: f32, color: crate::props::Color) -> usize {
    let before = rects.len();
    let (dx, dy) = ((b.0 - a.0).abs(), (b.1 - a.1).abs());
    let horizontal = dx >= dy;
    let (major, minor) = if horizontal { (dx, b.1 - a.1) } else { (dy, b.0 - a.0) };
    let dir = if horizontal { (b.0 - a.0).signum() } else { (b.1 - a.1).signum() };
    let (start_major, start_minor) = if horizontal { (a.0, a.1) } else { (a.1, a.0) };
    let at = |step: i32| -> i32 {
        if major == 0 {
            start_minor
        } else {
            start_minor + ((step as f64 * minor as f64) / major as f64).round() as i32
        }
    };
    let mut run_start = 0;
    let mut run_minor = at(0);
    let flush = |rects: &mut Vec<crate::scene::Rect>, from: i32, to: i32, minor_at: i32| {
        let (m0, m1) = (start_major + dir * from, start_major + dir * to);
        let (lo, hi) = (m0.min(m1), m0.max(m1));
        let len = (hi - lo) as f32 + dot;
        if horizontal {
            push(rects, lo as f32, minor_at as f32, len, dot, color);
        } else {
            push(rects, minor_at as f32, lo as f32, dot, len, color);
        }
    };
    for step in 1..=major {
        let m = at(step);
        if m != run_minor {
            flush(rects, run_start, step - 1, run_minor);
            run_start = step;
            run_minor = m;
        }
    }
    flush(rects, run_start, major, run_minor);
    rects.len() - before
}

/// Builds the XY frame.
pub fn build(input: &Input<'_>, source: &dyn Source, cache: &mut LaneCache) -> Scene {
    let mut scene = Scene::default();
    let s = input.scale.max(0.01);
    let line = s.round().max(1.0);
    let p = input.palette;
    let (left, top, side) = square(input.width, input.height, s);
    if side <= 0.0 {
        return scene;
    }
    // ---- border and grid ----
    for i in 1..DIVISIONS {
        let at = (i as f32 * side / DIVISIONS as f32).round();
        push(&mut scene.rects, left + at, top, line, side, p.grid);
        push(&mut scene.rects, left, top + at, side, line, p.grid);
    }
    push(&mut scene.rects, left, top, side, line, p.fg);
    push(&mut scene.rects, left, top + side - line, side, line, p.fg);
    push(&mut scene.rects, left, top, line, side, p.fg);
    push(&mut scene.rects, left + side - line, top, line, side, p.fg);
    scene.labels.push(Label {
        text: CAPTION.into(),
        x: left + 10.0 * s,
        y: top + 10.0 * s,
        align: Align::Left,
        size: TEXT_POINTS * s,
        color: p.fg,
        clip_left: left,
        clip_right: left + side,
    });
    // ---- the points ----
    let data: Option<XyPoints> = match source.xy_points(MAX_POINTS) {
        Ok(Some(points)) => {
            cache.xy = Some(points.clone());
            Some(points)
        }
        Ok(None) => {
            cache.xy = None;
            None
        }
        Err(Busy) => {
            scene.busy = true;
            cache.xy.clone()
        }
    };
    let Some(data) = data else { return scene };
    let color = input.trace_color.unwrap_or(p.fg);
    let mut seen: HashSet<(i32, i32)> = HashSet::new();
    let mut prev: Option<(i32, i32)> = None;
    let mut used = 0usize;
    for &pt in &data.points {
        if used >= RECT_BUDGET {
            break;
        }
        let px = pixel(pt, left, top, side, line);
        if !seen.insert(px) {
            // Already drawn: only the path continues from here.
            prev = Some(px);
            continue;
        }
        used += join(&mut scene.rects, prev.unwrap_or(px), px, line, color);
        prev = Some(px);
    }
    scene
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{props::Color, scene::Rect};

    #[test]
    fn the_square_is_centred_with_a_margin() {
        assert_eq!(square(300, 120, 1.0), (100.0, 10.0, 100.0));
        assert_eq!(square(120, 300, 1.0), (10.0, 100.0, 100.0));
        assert_eq!(square(600, 240, 2.0), (200.0, 20.0, 200.0));
        assert_eq!(square(15, 15, 1.0).2, 0.0);
    }

    #[test]
    fn points_map_to_the_corners_of_the_square() {
        assert_eq!(pixel((0, 0), 100.0, 10.0, 100.0, 1.0), (100, 109));
        assert_eq!(pixel((255, 255), 100.0, 10.0, 100.0, 1.0), (199, 10));
        assert_eq!(pixel((255, 128), 100.0, 10.0, 100.0, 1.0), (199, 59));
    }

    #[test]
    fn a_join_is_a_staircase_of_runs() {
        let mut rects: Vec<Rect> = vec![];
        let c = Color::rgba(1.0, 0.0, 0.0, 1.0);
        // Flat: one rectangle.
        assert_eq!(join(&mut rects, (0, 5), (9, 5), 1.0, c), 1);
        assert_eq!(rects[0].rect, [0.0, 5.0, 10.0, 1.0]);
        // A single point is a dot.
        rects.clear();
        assert_eq!(join(&mut rects, (3, 3), (3, 3), 2.0, c), 1);
        assert_eq!(rects[0].rect, [3.0, 3.0, 2.0, 2.0]);
        // Backwards and steep: vertical runs.
        rects.clear();
        join(&mut rects, (4, 10), (0, 0), 1.0, c);
        assert!(rects.len() >= 2 && rects.iter().all(|r| r.rect[3] >= 1.0));
        let covered: f32 = rects.iter().map(|r| r.rect[3]).sum();
        assert_eq!(covered, 11.0);
    }
}
