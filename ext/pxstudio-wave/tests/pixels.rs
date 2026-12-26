//! Offscreen pixel tests (design §5.3): the renderer draws into a texture
//! from a synthetic source, and the test reads the pixels back: edge
//! positions, levels, cursor and trigger lines, grid, decode boxes, the
//! ruler's text, HiDPI scale, and frames while the core is busy.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use futures_executor::block_on;
use nsh_gpu::{GpuContext, GpuFrame, GpuFrameParts, GpuRenderer, wgpu};
use pxstudio_wave::{
    Waveform,
    source::{AnalogColumns, AnnSpan, AnnSpans, Busy, LogicColumns, MathColumns, RenderView, Source, SpectrumColumns, XyPoints, column},
};
use serde_json::json;

/// Square waves: channel `c` toggles every `half[c]` samples, low first.
/// Annotations of decoder "uart": `spans`.
#[derive(Clone)]
struct Fake {
    xy: Arc<Mutex<Option<Vec<(u8, u8)>>>>,
    spectrum: Arc<Mutex<Option<Spec>>>,
    view: Arc<Mutex<RenderView>>,
    half: Vec<u64>,
    samples: u64,
    spans: AnnSpans,
    busy: Arc<AtomicBool>,
}

/// A synthetic spectrum: `base` everywhere, `peak` in the column a third in,
/// and `floor` (a run of columns) at 1e-7. Full scale 1 V, 1024 bins up to 150 kHz.
#[derive(Clone)]
struct Spec {
    y_mode: i32,
    base: f32,
    peak: f32,
    floor: Option<(usize, usize)>,
    scale: f64,
    offset: f64,
}
impl Fake {
    fn level(&self, ch: usize, k: u64) -> bool {
        (k / self.half[ch]) % 2 == 1
    }
}

impl Source for Fake {
    fn displayed(&self, _mix: f32) -> Option<(RenderView, bool)> {
        Some((self.view.lock().unwrap().clone(), false))
    }
    fn revision(&self) -> u64 {
        0
    }
    fn samplerate(&self) -> Result<f64, Busy> {
        Ok(1_000_000.0)
    }
    fn logic_columns(&self, channel: i32, start: f64, spc: f64, columns: u32) -> Result<Option<LogicColumns>, Busy> {
        if self.busy.load(Ordering::SeqCst) {
            return Err(Busy);
        }
        let ch = channel as usize;
        if ch >= self.half.len() {
            return Ok(None);
        }
        let mut out = Vec::new();
        for c in 0..columns as u64 {
            let a = (start + c as f64 * spc).ceil().max(0.0) as u64;
            let b = ((start + (c + 1) as f64 * spc).ceil().max(0.0) as u64).min(self.samples);
            if a >= b {
                out.push(0);
                continue;
            }
            let edge = (a.max(1)..b).any(|k| self.level(ch, k) != self.level(ch, k - 1));
            let mut v = column::DATA;
            if edge {
                v |= column::EDGE;
            }
            if self.level(ch, b - 1) {
                v |= column::LEVEL;
            }
            out.push(v);
        }
        let first = self.level(ch, start.max(0.0) as u64);
        Ok(Some(LogicColumns { first_level: first, sample_count: self.samples, columns: out }))
    }
    /// Channel 9: a ramp from 0 to 1 over the first 100 samples, then 1;
    /// one column per sample covers it exactly, a wider one spans its range.
    fn analog_columns(&self, channel: i32, start: f64, spc: f64, columns: u32) -> Result<Option<AnalogColumns>, Busy> {
        if channel != 9 {
            return Ok(None);
        }
        let v = |k: f64| (k / 100.0).clamp(0.0, 1.0) as f32;
        let (mut min, mut max) = (vec![], vec![]);
        for c in 0..columns as u64 {
            let a = start + c as f64 * spc;
            min.push(v(a));
            max.push(v(a + spc - 1.0).max(v(a)));
        }
        Ok(Some(AnalogColumns { sample_count: self.samples, min, max }))
    }
    /// A ramp from 0 to 1 over the first 100 samples, then 1, zero line at 0.25.
    fn math_columns(&self, start: f64, spc: f64, columns: u32) -> Result<Option<MathColumns>, Busy> {
        if self.busy.load(Ordering::SeqCst) {
            return Err(Busy);
        }
        let v = |k: f64| (k / 100.0).clamp(0.0, 1.0) as f32;
        let (mut min, mut max) = (vec![], vec![]);
        for c in 0..columns as u64 {
            let a = start + c as f64 * spc;
            min.push(v(a));
            max.push(v(a + spc - 1.0).max(v(a)));
        }
        Ok(Some(MathColumns { sample_count: self.samples, zero: 0.25, min, max }))
    }
    fn spectrum(&self, columns: u32) -> Result<Option<SpectrumColumns>, Busy> {
        if self.busy.load(Ordering::SeqCst) {
            return Err(Busy);
        }
        let Some(spec) = self.spectrum.lock().unwrap().clone() else { return Ok(None) };
        let mut v = vec![spec.base; columns as usize];
        v[columns as usize / 3] = spec.peak;
        if let Some((a, b)) = spec.floor {
            v[a..=b].fill(1e-7);
        }
        Ok(Some(SpectrumColumns {
            min: v.clone(),
            max: v,
            vmax: 1.0,
            y_mode: spec.y_mode,
            dbv_range: 100,
            nyquist_hz: 150_000.0,
            bin_hz: 150_000.0 / 1024.0,
            scale: spec.scale,
            offset: spec.offset,
            dc_ignored: true,
            first_bin: 1024.0 * spec.offset,
            bins_per_column: 1024.0 * spec.scale / columns as f64,
        }))
    }
    fn xy_points(&self, max_points: u32) -> Result<Option<XyPoints>, Busy> {
        if self.busy.load(Ordering::SeqCst) {
            return Err(Busy);
        }
        let points = self.xy.lock().unwrap().clone();
        Ok(points.map(|p| XyPoints { points: p.into_iter().take(max_points as usize).collect() }))
    }
    fn decode_spans(&self, decoder: &str, _row: i32, _s: f64, _spc: f64, _c: u32, _m: u32) -> Result<Option<AnnSpans>, Busy> {
        Ok((decoder == "uart").then(|| self.spans.clone()))
    }
    fn on_change(&self, _wake: Box<dyn Fn() + Send + Sync>) -> Box<dyn Send> {
        Box::new(())
    }
}

fn fake(width: f64, spp: f64) -> Fake {
    Fake {
        xy: Arc::new(Mutex::new(None)),
        spectrum: Arc::new(Mutex::new(None)),
        view: Arc::new(Mutex::new(RenderView {
            width,
            samples_per_point: spp,
            offset_samples: 0.0,
            cursors: vec![],
            y_cursors: vec![],
            trigger: None,
        })),
        half: vec![25, 10],
        samples: 1_000_000,
        spans: AnnSpans::default(),
        busy: Arc::new(AtomicBool::new(false)),
    }
}

const BG: [u8; 4] = [0, 0, 0, 255];
const GRID: [u8; 4] = [0x40, 0x40, 0x40, 255];
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const MAGENTA: [u8; 4] = [255, 0, 255, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

fn palette() -> serde_json::Value {
    json!({
        "waveBg": "#000000ff",
        "waveGrid": "#404040ff",
        "waveFg": "#c0c0c0ff",
        "cursor": "#00ff00ff",
        "trigger": "#ff00ffff",
        "selection": "#ffffff40",
        "decode": ["#ff8000ff", "#808000ff", "#0000ffff", "#00ffffff", "#ff0080ff", "#8000ffff", "#80ff00ff", "#ffff00ff"],
        "ann": [
            "#101010ff", "#202020ff", "#0000ffff", "#303030ff", "#404040ff", "#505050ff", "#606060ff", "#ffff00ff",
            "#707070ff", "#00ffffff", "#808080ff", "#909090ff", "#a0a0a0ff", "#b0b0b0ff", "#c0c0c0ff", "#d0d0d0ff"
        ],
        "annFg": "#ffffffff",
        "measure": "#00ff00ff"
    })
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

fn gpu() -> Option<Gpu> {
    let instance = wgpu::Instance::default();
    let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
    let (device, queue) = block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;
    Some(Gpu { device, queue })
}

/// Pixels of a rendered frame, RGBA.
struct Image {
    width: u32,
    data: Vec<u8>,
}

impl Image {
    fn at(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.width + x) * 4) as usize;
        [self.data[i], self.data[i + 1], self.data[i + 2], self.data[i + 3]]
    }
    /// The columns of row `y` whose pixel is `color`.
    fn columns(&self, y: u32, color: [u8; 4]) -> Vec<u32> {
        (0..self.width).filter(|&x| self.at(x, y) == color).collect()
    }
}

fn render(g: &Gpu, r: &mut Waveform, width: u32, height: u32, scale: f32) -> Image {
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = g.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let mut encoder = g.device.create_command_encoder(&Default::default());
    let mut events = Vec::new();
    {
        let mut frame = GpuFrame::new(GpuFrameParts::new(
            &g.device,
            &g.queue,
            &view,
            format,
            (width, height),
            scale,
            Default::default(),
            &mut encoder,
            &mut events,
        ));
        r.render(&mut frame);
    }
    let row = (width * 4).div_ceil(256) * 256;
    let buffer = g.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (row * height) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(height) },
        },
        wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
    );
    g.queue.submit(Some(encoder.finish()));
    buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
    g.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let mapped = buffer.slice(..).get_mapped_range().unwrap();
    let mut data = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        let start = (y * row) as usize;
        data.extend_from_slice(&mapped[start..start + (width * 4) as usize]);
    }
    Image { width, data }
}

fn renderer(g: &Gpu, source: Fake, layout: serde_json::Value, ruler: f64) -> Waveform {
    let mut r = Waveform::with_source(Box::new(source));
    r.prepare(&GpuContext::new(&g.device, &g.queue));
    r.set_prop("palette", Some(&palette()));
    r.set_prop("layout", Some(&layout));
    r.set_prop("ruler", Some(&json!(ruler)));
    r
}

macro_rules! gpu_or_skip {
    () => {
        match gpu() {
            Some(g) => g,
            None => {
                eprintln!("no GPU adapter: skipped");
                return;
            }
        }
    };
}

#[test]
fn logic_edges_and_levels_land_on_their_pixels() {
    let g = gpu_or_skip!();
    // One sample per point, channel 0 toggles every 25 samples.
    let src = fake(200.0, 1.0);
    let layout = json!([{ "kind": "logic", "y": 0, "height": 50, "channel": 0, "color": "#ff0000ff" }]);
    let mut r = renderer(&g, src, layout, 0.0);
    let img = render(&g, &mut r, 200, 100, 1.0);
    // pad = 10: high at y 10, low at y 39.
    let (high, low) = (10, 39);
    // Edges: vertical lines in the columns of samples 25, 50, ...
    let edges = img.columns(25, RED);
    assert_eq!(&edges[..4], &[25, 50, 75, 100], "{edges:?}");
    // Low first, then high from sample 25 to 49.
    assert_eq!(img.at(10, low), RED);
    assert_eq!(img.at(10, high), BG);
    assert_eq!(img.at(37, high), RED);
    assert_eq!(img.at(37, low), BG);
    assert_eq!(img.at(62, low), RED);
    // Nothing outside the lane.
    assert!(img.columns(60, RED).is_empty());
}

#[test]
fn zoomed_out_columns_fill_with_edges() {
    let g = gpu_or_skip!();
    // Channel 1 toggles every 10 samples; 40 samples per point: every
    // column has edges.
    let src = fake(100.0, 40.0);
    let layout = json!([{ "kind": "logic", "y": 0, "height": 50, "channel": 1, "color": "#ff0000ff" }]);
    let mut r = renderer(&g, src, layout, 0.0);
    let img = render(&g, &mut r, 100, 60, 1.0);
    assert_eq!(img.columns(25, RED).len(), 100);
}

#[test]
fn hidpi_scale_maps_points_to_pixels() {
    let g = gpu_or_skip!();
    let src = fake(200.0, 1.0);
    let layout = json!([{ "kind": "logic", "y": 0, "height": 50, "channel": 0, "color": "#ff0000ff" }]);
    let mut r = renderer(&g, src, layout, 0.0);
    // 2 pixels per point: sample 25 is at x = 50; lines are 2 pixels wide.
    let img = render(&g, &mut r, 400, 200, 2.0);
    let edges = img.columns(50, RED);
    assert_eq!(&edges[..4], &[50, 51, 100, 101], "{edges:?}");
}

#[test]
fn cursors_trigger_and_grid_lines() {
    let g = gpu_or_skip!();
    let src = fake(300.0, 1.0);
    {
        let mut v = src.view.lock().unwrap();
        v.cursors = vec![(7, 150)];
        v.trigger = Some(250);
    }
    let mut r = renderer(&g, src, json!([]), 24.0);
    let img = render(&g, &mut r, 300, 120, 1.0);
    // 1 µs per point: major ticks every 100 µs, at x = 0, 100, 200.
    assert_eq!(img.columns(100, GRID), vec![0, 100, 200]);
    // The cursor is dashed from the ruler down: four on, three off (y = 101 is on a dash, 100 in a gap).
    assert_eq!(img.columns(101, GREEN), vec![150]);
    assert_eq!(img.columns(100, GREEN), Vec::<u32>::new());
    assert_eq!(img.columns(100, MAGENTA), vec![250]);
    // The cursor's flag in the ruler, and the ruler's labels.
    assert_eq!(img.at(144, 15), GREEN);
    let lit = (0..90).filter(|&x| (2..20).any(|y| img.at(x, y) != BG && img.at(x, y) != GREEN)).count();
    assert!(lit > 5, "the ruler's text drew nothing ({lit} columns)");
}

#[test]
fn trigger_origin_shifts_the_ruler_and_flags_the_trigger() {
    let g = gpu_or_skip!();
    let src = fake(300.0, 1.0);
    src.view.lock().unwrap().trigger = Some(250);
    let mut r = renderer(&g, src, json!([]), 24.0);
    // From the start: ticks at 0, 100, 200; no flag on the trigger line.
    let img = render(&g, &mut r, 300, 120, 1.0);
    assert_eq!(img.columns(100, GRID), vec![0, 100, 200]);
    assert_ne!(img.at(244, 15), MAGENTA);
    // From the trigger: the zero tick is under the trigger line, so ticks are at 50, 150 (and 250,
    // covered by the trigger line), and the flag sits on the line in the ruler.
    r.set_prop("timeOrigin", Some(&json!("trigger")));
    let img = render(&g, &mut r, 300, 120, 1.0);
    assert_eq!(img.columns(100, GRID), vec![50, 150]);
    assert_eq!(img.columns(100, MAGENTA), vec![250]);
    assert_eq!(img.at(244, 15), MAGENTA);
    // Labels moved: the first tick's text (x 50..) differs from "0" at x 0; the left edge shows none.
    let lit = |x0: u32, x1: u32| (x0..x1).filter(|&x| (2..14).any(|y| img.at(x, y) != BG && img.at(x, y) != GRID)).count();
    assert!(lit(0, 40) == 0, "no label at the left edge from the trigger");
    assert!(lit(52, 100) > 5, "the -200 µs label");
    // Back to the start.
    r.set_prop("timeOrigin", Some(&json!("start")));
    let img = render(&g, &mut r, 300, 120, 1.0);
    assert_eq!(img.columns(100, GRID), vec![0, 100, 200]);
}

#[test]
fn trigger_origin_without_a_trigger_counts_from_the_start() {
    let g = gpu_or_skip!();
    let mut r = renderer(&g, fake(300.0, 1.0), json!([]), 24.0);
    r.set_prop("timeOrigin", Some(&json!("trigger")));
    let img = render(&g, &mut r, 300, 120, 1.0);
    assert_eq!(img.columns(100, GRID), vec![0, 100, 200]);
}

#[test]
fn scroll_y_moves_lanes_and_keeps_the_ruler_clear() {
    let g = gpu_or_skip!();
    let layout = json!([{ "kind": "logic", "y": 24, "height": 50, "channel": 0, "color": "#ff0000ff" }]);
    let mut r = renderer(&g, fake(200.0, 1.0), layout, 24.0);
    // Channel 0 is high from sample 25: its level line is at lane top + 10.
    let img = render(&g, &mut r, 200, 100, 1.0);
    assert_eq!(img.at(37, 34), RED);
    r.set_prop("scrollY", Some(&json!(20)));
    let img = render(&g, &mut r, 200, 100, 1.0);
    // Scrolled by 20: the high level (y 14) is under the ruler and is cut,
    // the low level of samples 50..75 (y 63 - 20) shows.
    assert_eq!(img.at(37, 34), BG);
    assert_eq!(img.at(62, 43), RED);
    // Nothing red in the ruler rows.
    assert!((0..24).all(|y| (0..200).all(|x| img.at(x, y) != RED)));
}

#[test]
fn hover_line_follows_the_prop() {
    let g = gpu_or_skip!();
    let mut r = renderer(&g, fake(100.0, 1.0), json!([]), 0.0);
    r.set_prop("hoverX", Some(&json!(42)));
    let img = render(&g, &mut r, 100, 40, 1.0);
    let lit: Vec<u32> = (0..100).filter(|&x| img.at(x, 20) != BG && img.at(x, 20) != GRID).collect();
    assert_eq!(lit, vec![42]);
}

#[test]
fn search_marker_line_lands_on_its_column_and_is_absent_when_null() {
    let g = gpu_or_skip!();
    let mut r = renderer(&g, fake(100.0, 1.0), json!([]), 24.0);
    r.set_prop("marker", Some(&json!(50)));
    let img = render(&g, &mut r, 100, 60, 1.0);
    // A tint of the cursor color (green) in the one column, below the ruler.
    let tint = |x: u32, y: u32| {
        let p = img.at(x, y);
        p[0] == 0 && p[2] == 0 && p[1] > 120 && p[1] < 180
    };
    let lit: Vec<u32> = (0..100).filter(|&x| tint(x, 40)).collect();
    assert_eq!(lit, vec![50]);
    // The triangle in the ruler: full cursor color, widest at the top, its point on the line.
    let green = |x: u32, y: u32| img.at(x, y) == GREEN;
    assert!((45..=55).all(|x| green(x, 18)), "base");
    assert!(!green(44, 18) && !green(56, 18));
    assert!(green(50, 23) && !green(49, 23) && !green(51, 23), "apex");
    // A null marker draws nothing.
    r.set_prop("marker", Some(&json!(null)));
    let img = render(&g, &mut r, 100, 60, 1.0);
    assert!((0..100).all(|x| img.at(x, 40) == BG || img.at(x, 40) == GRID));
    assert!((0..100).all(|x| img.at(x, 23) != GREEN));
}
fn span(start: u64, end: u64, class: i32, dense: bool, texts: &[&str]) -> AnnSpan {
    AnnSpan { start, end, class, dense, texts: texts.iter().map(|t| t.to_string()).collect() }
}
#[test]
fn decode_annotations_are_hexagons_in_their_type_color() {
    let g = gpu_or_skip!();
    let mut src = fake(200.0, 1.0);
    src.spans = AnnSpans {
        spans: vec![span(40, 120, 2, false, &["Data 0x55", "55"]), span(150, 170, 7, true, &[])],
        min_len: 20,
        max_len: 80,
        probes: vec![],
    };
    let layout = json!([{ "kind": "decode", "y": 0, "height": 30, "decoder": "uart", "row": 0 }]);
    let mut r = renderer(&g, src, layout, 0.0);
    let img = render(&g, &mut r, 200, 40, 1.0);
    // ann-3 (type 2) fills the box: from its left point at the middle row to
    // its full height inside; the corners before the end caps are cut.
    assert_eq!(img.at(41, 14), BLUE);
    assert_eq!(img.at(39, 14), BG);
    assert_eq!(img.at(60, 2), BLUE);
    assert_eq!(img.at(41, 2), BG);
    assert_eq!(img.at(118, 14), BLUE);
    assert_eq!(img.at(121, 14), BG);
    // Its longest text that fits, in ann-fg (white).
    let text = (60..100).filter(|&x| (6..24).any(|y| img.at(x, y)[0] > 200 && img.at(x, y)[1] > 200)).count();
    assert!(text > 5, "no annotation text");
    // A dense run: a band of ann-8 (type 7) darkened as PXTOOL's outline.
    let dense = img.at(160, 14);
    assert!((120..=135).contains(&dense[0]) && (120..=135).contains(&dense[1]) && dense[2] == 0, "{dense:?}");
}
#[test]
fn zoomed_out_decode_rows_ask_to_zoom_in() {
    let g = gpu_or_skip!();
    let mut src = fake(400.0, 1.0);
    // The widest annotation is 5 points: too narrow to show (PXTOOL's rule).
    src.spans = AnnSpans { spans: vec![span(10, 15, 2, false, &["A"])], min_len: 2, max_len: 5, probes: vec![] };
    let layout = json!([{ "kind": "decode", "y": 0, "height": 30, "decoder": "uart", "row": 0 }]);
    let mut r = renderer(&g, src, layout, 0.0);
    r.set_prop("zoomHint", Some(&json!("Zoom in for details")));
    let img = render(&g, &mut r, 400, 40, 1.0);
    // No box, a line across the middle broken in the centre for the text.
    assert_ne!(img.at(12, 15), BLUE);
    let lit = |x: u32| img.at(x, 15)[0] > 100;
    assert!(lit(10) && lit(60) && lit(340) && lit(390));
    let text = (120..280).filter(|&x| (4..26).any(|y| img.at(x, y)[0] > 150)).count();
    assert!(text > 20, "no hint text");
    // A hidden layer's row says "Unshown" the same way, without asking the core.
    let mut r = renderer(&g, fake(400.0, 1.0), json!([{ "kind": "decode", "y": 0, "height": 30, "decoder": "x", "row": -1 }]), 0.0);
    r.set_prop("unshown", Some(&json!("Unshown")));
    let img = render(&g, &mut r, 400, 40, 1.0);
    assert!(img.at(10, 15)[0] > 100 && img.at(390, 15)[0] > 100);
}
#[test]
fn data_bits_mark_the_channels_they_read() {
    let g = gpu_or_skip!();
    let mut src = fake(200.0, 1.0);
    // A UART data bit (type 209) on RX (channel 0, type 209); TX (channel 1,
    // type 210) is another bit's channel and gets no mark.
    src.spans = AnnSpans {
        spans: vec![span(10, 60, 209, false, &["1"])],
        min_len: 50,
        max_len: 50,
        probes: vec![(0, 209), (1, 210)],
    };
    let layout = json!([
        { "kind": "logic", "y": 0, "height": 40, "channel": 0, "color": "#ff0000ff" },
        { "kind": "logic", "y": 40, "height": 40, "channel": 1, "color": "#ff0000ff" },
        { "kind": "decode", "y": 80, "height": 30, "decoder": "uart", "row": 0 }
    ]);
    let mut r = renderer(&g, src, layout, 0.0);
    let img = render(&g, &mut r, 200, 110, 1.0);
    // A dot in ann-10 (type 9) at the bit's middle on channel 0's middle.
    let cyan = [0, 255, 255, 255];
    assert_eq!(img.at(35, 20), cyan);
    assert_eq!(img.at(34, 19), cyan);
    assert_ne!(img.at(40, 20), cyan);
    assert!((0..200).all(|x| img.at(x, 60) != cyan), "no mark on channel 1");
}
#[test]
fn lanes_are_tinted_and_logic_lanes_have_a_midline() {
    let g = gpu_or_skip!();
    let layout = json!([
        { "kind": "logic", "y": 0, "height": 40, "channel": 0, "color": "#ff0000ff" },
        { "kind": "decode", "y": 40, "height": 30, "decoder": "none", "row": 0, "slot": 2 }
    ]);
    let mut r = renderer(&g, fake(200.0, 1.0), layout, 0.0);
    let img = render(&g, &mut r, 200, 70, 1.0);
    assert_eq!(img.at(5, 3), BG, "off by default");
    r.set_prop("laneTint", Some(&json!(true)));
    r.set_prop("midline", Some(&json!(true)));
    let img = render(&g, &mut r, 200, 70, 1.0);
    // The trace color at 38/255 on a dark background; the decoder's slot color.
    let p = img.at(5, 3);
    assert!((35..=41).contains(&p[0]) && p[1] == 0 && p[2] == 0, "{p:?}");
    let p = img.at(5, 50);
    assert!(p[0] == 0 && p[1] == 0 && (35..=41).contains(&p[2]), "{p:?}");
    // The midline: dots of one pixel, two apart.
    assert!(img.at(0, 20)[1] > 50 && img.at(3, 20)[1] > 50);
    assert_eq!(img.at(1, 20)[1], 0);
}
#[test]
fn the_pulse_measure_draws_arrows_between_the_edges() {
    let g = gpu_or_skip!();
    let layout = json!([{ "kind": "logic", "y": 0, "height": 40, "channel": 0, "color": "#ff0000ff" }]);
    let mut r = renderer(&g, fake(200.0, 1.0), layout, 0.0);
    r.set_prop("pulse", Some(&json!({ "y": 20, "start": 10, "mid": 60, "end": 110 })));
    let img = render(&g, &mut r, 200, 40, 1.0);
    assert_eq!(img.at(30, 20), GREEN);
    assert_eq!(img.at(90, 20), GREEN);
    assert_ne!(img.at(5, 20), GREEN);
    assert_ne!(img.at(115, 20), GREEN);
    // The heads: diagonals from each end.
    assert_eq!(img.at(12, 18), GREEN);
    assert_eq!(img.at(12, 22), GREEN);
    r.set_prop("pulse", Some(&json!(null)));
    let img = render(&g, &mut r, 200, 40, 1.0);
    assert_ne!(img.at(30, 20), GREEN);
}
#[test]
fn a_busy_core_keeps_the_last_frame_and_asks_for_another() {
    let g = gpu_or_skip!();
    let src = fake(200.0, 1.0);
    let busy = src.busy.clone();
    let layout = json!([{ "kind": "logic", "y": 0, "height": 50, "channel": 0, "color": "#ff0000ff" }]);
    let mut r = renderer(&g, src, layout, 0.0);
    let first = render(&g, &mut r, 200, 60, 1.0);
    assert!(!r.animating());
    busy.store(true, Ordering::SeqCst);
    let second = render(&g, &mut r, 200, 60, 1.0);
    assert!(r.animating(), "a busy frame asks for another");
    assert_eq!(first.data, second.data);
    busy.store(false, Ordering::SeqCst);
    render(&g, &mut r, 200, 60, 1.0);
    assert!(!r.animating());
}

#[test]
fn analog_lanes_draw_their_envelope() {
    let g = gpu_or_skip!();
    // A 100-point lane: the pad is 10, so 0 is at y 89 and 1 at y 10.
    let layout = json!([{ "kind": "analog", "y": 0, "height": 100, "channel": 9, "color": "#ff0000ff" }]);
    let mut r = renderer(&g, fake(200.0, 1.0), layout, 0.0);
    let img = render(&g, &mut r, 200, 100, 1.0);
    let red = |x: u32| (0..100).filter(|&y| img.at(x, y) == RED).collect::<Vec<_>>();
    assert_eq!(red(0), vec![89]);
    assert_eq!(red(50), vec![50]);
    assert_eq!(red(150), vec![10]);
    // Zoomed out (10 samples a column), a column spans its range.
    let mut r = renderer(&g, fake(200.0, 10.0), json!([{ "kind": "dso", "y": 0, "height": 100, "channel": 9, "color": "#ff0000ff" }]), 0.0);
    let img = render(&g, &mut r, 200, 100, 1.0);
    let lit: Vec<u32> = (0..100).filter(|&y| img.at(2, y) == RED).collect();
    assert_eq!(lit, (66..=73).collect::<Vec<_>>());
}
#[test]
fn analog_lane_value_axis_and_out_of_range_label() {
    let g = gpu_or_skip!();
    // A 100-point lane: 0 is at y 89 and 1 at y 10; an axis of -2.5..2.5 V puts
    // 0 V in the middle (y 50), the only tick at a 5 V step.
    let plain = json!([{ "kind": "analog", "y": 0, "height": 100, "channel": 9, "color": "#ff0000ff" }]);
    let axis = json!([{ "kind": "analog", "y": 0, "height": 100, "channel": 9, "color": "#ff0000ff", "axis": { "min": -2.5, "max": 2.5 } }]);
    let ink = |img: &Image, xs: std::ops::Range<u32>, ys: std::ops::Range<u32>| {
        xs.flat_map(|x| ys.clone().map(move |y| (x, y))).filter(|&(x, y)| {
            let p = img.at(x, y);
            p != BG && p != GRID && p != RED
        }).count()
    };
    let mut r = renderer(&g, fake(200.0, 1.0), plain, 0.0);
    let bare = render(&g, &mut r, 200, 100, 1.0);
    assert_eq!(ink(&bare, 0..40, 40..60), 0, "no axis without the prop");
    let mut r = renderer(&g, fake(200.0, 1.0), axis, 0.0);
    let img = render(&g, &mut r, 200, 100, 1.0);
    // The tick mark at the left edge, and the label "0 V" beside it.
    assert_ne!(img.at(1, 50), BG);
    assert!(ink(&img, 6..30, 42..58) > 8, "the 0 V label");
    // Out of range needs its text; the ramp reaches both ends of the range.
    assert_eq!(ink(&img, 100..200, 0..16), 0, "no label without the text");
    r.set_prop("outOfRange", Some(&json!("Out of range")));
    let img = render(&g, &mut r, 200, 100, 1.0);
    let magenta = (100..200).flat_map(|x| (0..16).map(move |y| (x, y))).filter(|&(x, y)| {
        let p = img.at(x, y);
        p[0] > 100 && p[2] > 100 && p[1] < 80
    }).count();
    assert!(magenta > 20, "the out-of-range label at the lane's top right");
}
#[test]
fn y_cursors_draw_a_dashed_level_and_a_value_flag_in_their_lane() {
    let g = gpu_or_skip!();
    // A 100-point lane with an axis of -2.5..2.5 V: 1.25 V is at y 30 and -2 V at y 81
    // (0 V at 50: 89 - fraction * 79).
    let layout = json!([{ "kind": "analog", "y": 0, "height": 100, "channel": 9, "color": "#ff0000ff", "axis": { "min": -2.5, "max": 2.5 } }]);
    let src = fake(200.0, 1.0);
    // Channel 3 has no lane, 9 V is outside the axis: neither draws.
    src.view.lock().unwrap().y_cursors = vec![(5, 9, 1.25), (6, 9, -2.0), (7, 3, 0.0), (8, 9, 9.0)];
    let mut r = renderer(&g, src, layout, 0.0);
    let img = render(&g, &mut r, 200, 100, 1.0);
    // The cursor color (green), on rows 30 and 81 only: column 8 is in a dash
    // (dashes are four pixels long with three between).
    let green: Vec<u32> = (0..100).filter(|&y| img.at(8, y) == GREEN).collect();
    assert_eq!(green, vec![30, 81]);
    // Dashed: the line is there, with gaps (a column in a gap is not green).
    let dashes = img.columns(30, GREEN).into_iter().filter(|&x| x < 100).count();
    assert!((40..70).contains(&dashes), "{dashes} green pixels of 100");
    assert_eq!(img.at(0, 30), GREEN);
    assert_ne!(img.at(5, 30), GREEN);
    // The flag at the right edge: a green box centred on the line, with the text cut out of it.
    assert_eq!(img.at(199, 30), GREEN);
    assert_eq!(img.at(199, 24), GREEN);
    assert_ne!(img.at(199, 21), GREEN, "the box is 14 rows tall");
    let text = (150..200).flat_map(|x| (24..37).map(move |y| (x, y))).filter(|&(x, y)| img.at(x, y) != GREEN).count();
    assert!(text > 10, "the flag's text ({text} pixels)");
    // Nothing for the other channel's 0 V (row 50 has the axis tick, not the cursor color).
    assert_eq!(img.columns(50, GREEN), Vec::<u32>::new());
}

#[test]
fn y_cursors_follow_the_lane_scroll_and_need_an_axis() {
    let g = gpu_or_skip!();
    let with_axis = json!([{ "kind": "dso", "y": 24, "height": 100, "channel": 9, "color": "#ff0000ff", "axis": { "min": -2.5, "max": 2.5 } }]);
    let without = json!([{ "kind": "dso", "y": 24, "height": 100, "channel": 9, "color": "#ff0000ff" }]);
    let make = || {
        let src = fake(200.0, 1.0);
        src.view.lock().unwrap().y_cursors = vec![(5, 9, 1.25)];
        src
    };
    // Under a 24-point ruler the lane's 1.25 V is at 24 + 30.
    let mut r = renderer(&g, make(), with_axis.clone(), 24.0);
    let img = render(&g, &mut r, 200, 130, 1.0);
    assert_eq!(img.at(0, 54), GREEN);
    r.set_prop("scrollY", Some(&json!(20)));
    let img = render(&g, &mut r, 200, 130, 1.0);
    assert_eq!(img.at(0, 34), GREEN, "scrolled with the lane");
    assert_ne!(img.at(0, 54), GREEN);
    // Scrolled until the level is under the ruler: cut, not drawn over it.
    r.set_prop("scrollY", Some(&json!(40)));
    let img = render(&g, &mut r, 200, 130, 1.0);
    assert!((0..24).all(|y| (0..200).all(|x| img.at(x, y) != GREEN)));
    // No axis, no volts: nothing.
    let mut r = renderer(&g, make(), without, 24.0);
    let img = render(&g, &mut r, 200, 130, 1.0);
    assert!((0..130).all(|y| (0..200).all(|x| img.at(x, y) != GREEN)));
}

#[test]
fn y_cursors_scale_with_the_display() {
    let g = gpu_or_skip!();
    let layout = json!([{ "kind": "analog", "y": 0, "height": 100, "channel": 9, "color": "#ff0000ff", "axis": { "min": -2.5, "max": 2.5 } }]);
    let src = fake(100.0, 1.0);
    src.view.lock().unwrap().y_cursors = vec![(5, 9, 1.25)];
    let mut r = renderer(&g, src, layout, 0.0);
    // At 2 pixels a point: the pad is 20, the range 20..178 and 1.25 V at 0.75 of it: row 59.5 rounds to 60,
    // two pixels thick.
    let img = render(&g, &mut r, 200, 200, 2.0);
    let rows: Vec<u32> = (0..200).filter(|&y| img.at(0, y) == GREEN).collect();
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[1], rows[0] + 1);
    assert!((58..=62).contains(&rows[0]), "{rows:?}");
}

#[test]
fn math_lane_draws_its_envelope_and_a_dotted_zero_line() {
    let g = gpu_or_skip!();
    // A 100-point lane: the pad is 10, so 0 is at y 89 and 1 at y 10; the
    // zero line (0.25) is at y 89 - 0.25 * 79 = 69.
    let layout = json!([{ "kind": "math", "y": 0, "height": 100, "color": "#ff0000ff" }]);
    let mut r = renderer(&g, fake(200.0, 1.0), layout, 0.0);
    let img = render(&g, &mut r, 200, 100, 1.0);
    let red = |x: u32| (0..100).filter(|&y| img.at(x, y) == RED).collect::<Vec<_>>();
    assert_eq!(red(0), vec![89]);
    assert_eq!(red(50), vec![50]);
    assert_eq!(red(150), vec![10]);
    // The dotted line: dashes of 4, gaps of 4, in a tint of the lane color.
    let dash = |x: u32| img.at(x, 69);
    assert_ne!(dash(1), BG, "a dash at the start");
    assert_eq!(dash(5), BG, "a gap after it");
    assert_ne!(dash(9), BG, "the next dash");
    assert_eq!(dash(13), BG);
    // Right of the ramp the trace is at the top; the tinted line is darker than the trace.
    assert!(dash(1)[0] < 255 && dash(1)[0] > 60, "{:?}", dash(1));
}
#[test]
fn a_busy_math_lane_keeps_its_last_geometry() {
    let g = gpu_or_skip!();
    let src = fake(200.0, 1.0);
    let busy = src.busy.clone();
    let layout = json!([{ "kind": "math", "y": 0, "height": 100, "color": "#ff0000ff" }]);
    let mut r = renderer(&g, src, layout, 0.0);
    let first = render(&g, &mut r, 200, 100, 1.0);
    assert!(!r.animating());
    busy.store(true, Ordering::SeqCst);
    let second = render(&g, &mut r, 200, 100, 1.0);
    assert!(r.animating(), "a busy frame asks for another");
    assert_eq!(first.data, second.data);
    busy.store(false, Ordering::SeqCst);
    let third = render(&g, &mut r, 200, 100, 1.0);
    assert!(!r.animating());
    assert_eq!(first.data, third.data);
}

fn spectrum_renderer(g: &Gpu, spec: Spec) -> (Waveform, Arc<Mutex<Option<Spec>>>, Arc<AtomicBool>) {
    let src = fake(300.0, 1.0);
    *src.spectrum.lock().unwrap() = Some(spec);
    let (shared, busy) = (src.spectrum.clone(), src.busy.clone());
    let mut r = renderer(g, src, json!([]), 24.0);
    r.set_prop("view", Some(&json!("spectrum")));
    r.set_prop("traceColor", Some(&json!("#ff0000ff")));
    (r, shared, busy)
}
fn linear() -> Spec {
    Spec { y_mode: 0, base: 0.1, peak: 0.5, floor: None, scale: 1.0, offset: 0.0 }
}
/// Rows of column `x` drawn in `color`.
fn rows(img: &Image, x: u32, color: [u8; 4]) -> Vec<u32> {
    (0..img.data.len() as u32 / 4 / img.width).filter(|&y| img.at(x, y) == color).collect()
}
/// Pixels in the box that are text: not the background, a grid line or the trace.
fn ink(img: &Image, x: std::ops::Range<u32>, y: std::ops::Range<u32>) -> usize {
    let mut n = 0;
    for yy in y {
        for xx in x.clone() {
            let p = img.at(xx, yy);
            if p != BG && p != GRID && p != RED {
                n += 1;
            }
        }
    }
    n
}
#[test]
fn spectrum_bars_peak_at_the_linear_height() {
    let g = gpu_or_skip!();
    let (mut r, _, _) = spectrum_renderer(&g, linear());
    let img = render(&g, &mut r, 300, 120, 1.0);
    // Plot: rows 24..119 (95 rows above the last one): 0.1 is at 119 - 10 = 109,
    // 0.5 at 119 - 48 = 71. The peak's column goes from its top down to where
    // the neighbour joins; the flat columns are one pixel.
    assert_eq!(rows(&img, 50, RED), vec![109]);
    assert_eq!(rows(&img, 99, RED), vec![109]);
    assert_eq!(rows(&img, 100, RED), (71..=109).collect::<Vec<_>>());
    assert_eq!(rows(&img, 101, RED), (71..=109).collect::<Vec<_>>());
    assert_eq!(rows(&img, 102, RED), vec![109]);
    // Nothing above the peak.
    assert!((24..71).all(|y| (0..300).all(|x| img.at(x, y) != RED)));
}
#[test]
fn spectrum_dbv_maps_levels_and_clamps_at_the_floor() {
    let g = gpu_or_skip!();
    let spec = Spec { y_mode: 1, base: 0.01, peak: 0.1, floor: Some((150, 160)), ..linear() };
    let (mut r, _, _) = spectrum_renderer(&g, spec);
    let img = render(&g, &mut r, 300, 120, 1.0);
    // Full scale 1 V is 0 dBV, the range 100: -40 dBV is 0.6 -> 119 - 57 = 62,
    // -20 dBV is 0.8 -> 119 - 76 = 43; below -100 dBV the floor is the bottom row.
    assert_eq!(rows(&img, 50, RED), vec![62]);
    assert_eq!(rows(&img, 100, RED), (43..=62).collect::<Vec<_>>());
    assert_eq!(rows(&img, 155, RED), vec![119]);
    assert_eq!(rows(&img, 161, RED), (62..=119).collect::<Vec<_>>(), "the line climbs back from the floor");
    // The ruler reads in dBV: its labels exist next to the divisions.
    assert!(ink(&img, 230..294, 55..70) > 5, "a dBV label at the 0.6 division (y 62)");
}
#[test]
fn spectrum_axes_ticks_and_labels() {
    let g = gpu_or_skip!();
    let (mut r, shared, _) = spectrum_renderer(&g, linear());
    let img = render(&g, &mut r, 300, 120, 1.0);
    // 150 kHz over 300 points is 500 Hz a point: major ticks every 50 kHz, at 0, 100, 200.
    // (Right of x 250 the ruler's labels may blend to the grid color.)
    let grid = |img: &Image, y| img.columns(y, GRID).into_iter().filter(|&x| x < 250).collect::<Vec<_>>();
    assert_eq!(grid(&img, 60), vec![0, 100, 200]);
    // Five divisions: grid rows at 0.2 .. 1.0 of the plot (119 - 19k).
    for y in [100, 81, 62, 43, 24] {
        assert_eq!(img.at(150, y), GRID, "grid row {y}");
    }
    // Labels: `0Hz` after the first tick, `50KHz` after the second, values by the ruler.
    assert!(ink(&img, 3..30, 2..20) > 5, "0Hz");
    assert!(ink(&img, 103..150, 2..20) > 10, "50KHz");
    assert!(ink(&img, 240..294, 74..88) > 5, "a value at the 0.4 division");
    // Delta frequency, bottom right.
    assert!(ink(&img, 200..294, 100..118) > 10, "delta frequency");
    // Zoomed to the middle half: 37.5 kHz to 112.5 kHz, ticks every 50 kHz at 50 and 250.
    *shared.lock().unwrap() = Some(Spec { scale: 0.5, offset: 0.25, ..linear() });
    let img = render(&g, &mut r, 300, 120, 1.0);
    assert_eq!(grid(&img, 60), vec![50]);
    assert_eq!(img.at(250, 72), GRID);
    assert!(ink(&img, 53..100, 2..20) > 10, "50KHz at the first tick");
}
#[test]
fn spectrum_hover_line_dot_and_readout() {
    let g = gpu_or_skip!();
    let (mut r, _, _) = spectrum_renderer(&g, linear());
    let before = render(&g, &mut r, 300, 120, 1.0);
    r.set_prop("hoverX", Some(&json!(100)));
    let img = render(&g, &mut r, 300, 120, 1.0);
    // The line through the plot (not the ruler), where the pointer is.
    assert_ne!(img.at(100, 40), before.at(100, 40));
    assert_eq!(img.at(100, 10), before.at(100, 10));
    // The readout sits right of the peak, above it (rows 57..71).
    assert!(ink(&img, 106..230, 55..72) > 20, "value@frequency");
    assert_eq!(ink(&before, 106..230, 55..72), 0);
    // Near the right edge it flips to the left of the pointer.
    r.set_prop("hoverX", Some(&json!(290)));
    let img = render(&g, &mut r, 300, 120, 1.0);
    assert!(ink(&img, 150..284, 90..108) > 20, "the readout left of the pointer");
}
#[test]
fn a_busy_spectrum_keeps_its_last_frame() {
    let g = gpu_or_skip!();
    let (mut r, _, busy) = spectrum_renderer(&g, linear());
    let first = render(&g, &mut r, 300, 120, 1.0);
    assert!(!r.animating());
    busy.store(true, Ordering::SeqCst);
    let second = render(&g, &mut r, 300, 120, 1.0);
    assert!(r.animating(), "a busy frame asks for another");
    assert_eq!(first.data, second.data);
    busy.store(false, Ordering::SeqCst);
    let third = render(&g, &mut r, 300, 120, 1.0);
    assert!(!r.animating());
    assert_eq!(first.data, third.data);
}
#[test]
fn an_empty_spectrum_draws_only_the_background_and_the_time_view_is_unchanged() {
    let g = gpu_or_skip!();
    let (mut r, shared, _) = spectrum_renderer(&g, linear());
    *shared.lock().unwrap() = None;
    let img = render(&g, &mut r, 300, 120, 1.0);
    assert!(img.data.chunks(4).all(|p| p == BG));
    // Back to the time view: the time ruler's grid is there.
    r.set_prop("view", Some(&json!("time")));
    let img = render(&g, &mut r, 300, 120, 1.0);
    assert_eq!(img.columns(100, GRID), vec![0, 100, 200]);
}
#[test]
fn spectrum_hidpi_scale_2_geometry() {
    let g = gpu_or_skip!();
    let (mut r, _, _) = spectrum_renderer(&g, linear());
    // 300 x 120 points at scale 2: the ruler is 48 px, a line 2 px, the plot 190 px
    // above the last row pair: 0.1 -> 238 - 19 = 219, 0.5 -> 238 - 95 = 143.
    let img = render(&g, &mut r, 600, 240, 2.0);
    // 600 columns: the peak is in column 200, bars are two pixels wide.
    assert_eq!(rows(&img, 200, RED), (143..=220).collect::<Vec<_>>());
    assert_eq!(rows(&img, 201, RED), (143..=220).collect::<Vec<_>>());
    assert_eq!(rows(&img, 100, RED), vec![219, 220]);
    // Major ticks every 100 points = 200 px.
    assert_eq!(img.columns(120, GRID).into_iter().filter(|&x| x < 500).collect::<Vec<_>>(), vec![0, 1, 200, 201, 400, 401]);
    // The divisions: 0.2 at 238 - 38 = 200.
    assert_eq!(img.at(300, 200), GRID);
    assert_eq!(img.at(300, 201), GRID);
}

fn xy_renderer(g: &Gpu, points: Option<Vec<(u8, u8)>>) -> (Waveform, Arc<Mutex<Option<Vec<(u8, u8)>>>>, Arc<AtomicBool>) {
    let src = fake(300.0, 1.0);
    *src.xy.lock().unwrap() = points;
    let (shared, busy) = (src.xy.clone(), src.busy.clone());
    let mut r = renderer(g, src, json!([]), 24.0);
    r.set_prop("view", Some(&json!("xy")));
    r.set_prop("traceColor", Some(&json!("#ff0000ff")));
    (r, shared, busy)
}
const FG: [u8; 4] = [0xc0, 0xc0, 0xc0, 255];
/// A circle of radius 127 around (128, 128), `n` points, closed.
fn circle(n: usize) -> Vec<(u8, u8)> {
    (0..=n)
        .map(|i| {
            let a = i as f64 / n as f64 * std::f64::consts::TAU;
            ((128.0 + 127.0 * a.cos()).round() as u8, (128.0 + 127.0 * a.sin()).round() as u8)
        })
        .collect()
}
fn red_count(img: &Image) -> usize {
    img.data.chunks(4).filter(|p| *p == RED).count()
}

#[test]
fn xy_square_border_and_grid_are_centred_for_a_wide_view() {
    let g = gpu_or_skip!();
    let (mut r, _, _) = xy_renderer(&g, None);
    // 300 x 120: the square is 100 points with a 10 point margin, at x 100..200, y 10..110.
    let img = render(&g, &mut r, 300, 120, 1.0);
    for (x, y) in [(100, 10), (199, 10), (100, 109), (199, 109), (150, 10), (100, 60), (199, 60), (150, 109)] {
        assert_eq!(img.at(x, y), FG, "border at {x},{y}");
    }
    // Nothing outside the square.
    assert_eq!(img.at(99, 60), BG);
    assert_eq!(img.at(200, 60), BG);
    assert_eq!(img.at(150, 9), BG);
    assert_eq!(img.at(150, 110), BG);
    // 10 x 10 divisions: grid columns every 10 pixels inside, rows too (away from the caption).
    assert_eq!(img.columns(15, GRID).into_iter().filter(|x| (100..200).contains(x)).collect::<Vec<_>>(), (1..10).map(|i| 100 + i * 10).collect::<Vec<_>>());
    assert_eq!(img.at(105, 70), GRID);
    assert_eq!(img.at(105, 80), GRID);
    assert_eq!(img.at(105, 75), BG);
    // The caption sits inside the top left corner.
    assert!(ink(&img, 110..198, 20..32) > 20, "Lissajous Figure");
    assert_eq!(ink(&img, 0..99, 0..120), 0);
    // The ruler's frequency ticks of the other views are not here.
    assert_eq!(img.at(0, 0), BG);
}

#[test]
fn xy_square_is_centred_for_a_tall_view_and_scales_with_hidpi() {
    let g = gpu_or_skip!();
    let (mut r, _, _) = xy_renderer(&g, None);
    // 120 x 300 view: x 10..110, y 100..200.
    let img = render(&g, &mut r, 120, 300, 1.0);
    assert_eq!(img.at(10, 100), FG);
    assert_eq!(img.at(109, 199), FG);
    assert_eq!(img.at(9, 150), BG);
    assert_eq!(img.at(110, 150), BG);
    assert_eq!(img.at(60, 99), BG);
    assert_eq!(img.at(60, 200), BG);
    // Scale 2: 600 x 240 px, a 200 px square at x 200..400, y 20..220, 2 px lines.
    let img = render(&g, &mut r, 600, 240, 2.0);
    for (x, y) in [(200, 20), (201, 21), (399, 219), (398, 218), (200, 120)] {
        assert_eq!(img.at(x, y), FG, "border at {x},{y}");
    }
    assert_eq!(img.at(199, 120), BG);
    assert_eq!(img.at(402, 120), BG);
    // Grid every 20 px.
    assert_eq!(img.at(220, 110), GRID);
    assert_eq!(img.at(221, 110), GRID);
    assert_eq!(img.at(230, 110), BG);
}

#[test]
fn xy_a_circle_lands_on_its_pixels() {
    let g = gpu_or_skip!();
    let (mut r, _, _) = xy_renderer(&g, Some(circle(360)));
    let img = render(&g, &mut r, 300, 120, 1.0);
    // The cardinal points: x 255 / y 128 is the right edge, 0 the left, y 255 the top, 0 the bottom.
    assert_eq!(img.at(199, 59), RED, "right");
    assert_eq!(img.at(100, 59), RED, "left");
    assert_eq!(img.at(150, 10), RED, "top");
    assert_eq!(img.at(150, 109), RED, "bottom");
    // A 45 degree point: 128 + 127 * 0.7071 = 217.8 -> 218, y up: x = 100 + round(218/255*99) = 185,
    // y = 10 + round(37/255*99) = 24.
    assert_eq!(img.at(185, 24), RED, "upper right");
    // Inside the ring and outside it nothing is drawn, except the grid.
    assert_eq!(img.at(135, 75), BG);
    assert_eq!(img.at(105, 15), BG);
    // The ring is a closed line: about two pixels per step around it, far below the cap.
    let n = red_count(&img);
    assert!((250..1000).contains(&n), "{n} red pixels");
    assert!(r.last_stats().rects < 1000, "{:?}", r.last_stats());
}

#[test]
fn xy_a_diagonal_ramp_fills_the_diagonal() {
    let g = gpu_or_skip!();
    let ramp: Vec<(u8, u8)> = (0..=255u16).map(|i| (i as u8, i as u8)).collect();
    let (mut r, _, _) = xy_renderer(&g, Some(ramp));
    let img = render(&g, &mut r, 300, 120, 1.0);
    // Bottom left to top right, one pixel in each column (the caption covers the top left of the
    // square, rows 20 to 32, so the columns it hides are not checked).
    assert_eq!(img.at(100, 109), RED);
    assert_eq!(img.at(199, 10), RED);
    for k in (0..100u32).filter(|k| 109 - k > 34 || *k > 90) {
        let reds = rows(&img, 100 + k, RED);
        assert!(!reds.is_empty(), "column {k}");
        let expect = 109 - k;
        assert!(reds.iter().any(|y| y.abs_diff(expect) <= 1), "column {k}: {reds:?} near {expect}");
    }
    // Off the diagonal: empty.
    assert_eq!(img.at(115, 35), BG);
    assert_eq!(img.at(185, 95), BG);
}

#[test]
fn xy_busy_keeps_the_last_frame_and_no_data_draws_the_square_only() {
    let g = gpu_or_skip!();
    let (mut r, shared, busy) = xy_renderer(&g, Some(circle(120)));
    let first = render(&g, &mut r, 300, 120, 1.0);
    assert!(red_count(&first) > 100);
    assert!(!r.animating());
    busy.store(true, Ordering::SeqCst);
    let second = render(&g, &mut r, 300, 120, 1.0);
    assert!(r.animating(), "a busy frame asks for another");
    assert_eq!(first.data, second.data);
    busy.store(false, Ordering::SeqCst);
    let third = render(&g, &mut r, 300, 120, 1.0);
    assert!(!r.animating());
    assert_eq!(first.data, third.data);
    // No data: the frame has no points.
    *shared.lock().unwrap() = None;
    let none = render(&g, &mut r, 300, 120, 1.0);
    assert_eq!(red_count(&none), 0);
    assert_eq!(none.at(100, 10), FG);
    // Back to the time view: the square is gone.
    r.set_prop("view", Some(&json!("time")));
    let time = render(&g, &mut r, 300, 120, 1.0);
    assert_ne!(time.at(100, 10), FG);
}

#[test]
fn xy_the_rect_budget_caps_a_noisy_capture() {
    let g = gpu_or_skip!();
    // Pseudo-random points (a linear congruential generator): nearly every pixel of the
    // square is hit, with long joins between them.
    let mut state = 12345u32;
    let mut next = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (state >> 24) as u8
    };
    let noise: Vec<(u8, u8)> = (0..200_000).map(|_| (next(), next())).collect();
    let (mut r, _, _) = xy_renderer(&g, Some(noise));
    let img = render(&g, &mut r, 300, 120, 1.0);
    let stats = r.last_stats();
    // The frame's own rectangles (border, grid) are a few dozen; the points stop at the budget
    // (one join may overshoot it by its length).
    assert!(stats.rects <= pxstudio_wave::xy::RECT_BUDGET + 200, "{stats:?}");
    assert!(stats.rects > 1000, "{stats:?}");
    assert!(red_count(&img) > 1000);
}
#[test]
fn hover_measure_reads_the_analog_value_under_the_pointer() {
    let g = gpu_or_skip!();
    // The ramp of channel 9: 0..1 over 100 samples, on a 0..5 V axis; sample 50 is 2.5 V at y 50.
    let layout = json!([{ "kind": "analog", "y": 0, "height": 100, "channel": 9, "color": "#ff0000ff", "axis": { "min": 0, "max": 5 } }]);
    let mut r = renderer(&g, fake(200.0, 1.0), layout, 0.0);
    r.set_prop("hoverX", Some(&json!(50)));
    r.set_prop("hoverY", Some(&json!(30)));
    let off = render(&g, &mut r, 200, 100, 1.0);
    r.set_prop("hoverMeasure", Some(&json!(true)));
    let img = render(&g, &mut r, 200, 100, 1.0);
    // The square around the point: its outline in fg, its middle in bg.
    let fg = [0xc0, 0xc0, 0xc0, 255];
    assert_eq!(img.at(47, 50), fg);
    assert_eq!(img.at(53, 47), fg);
    assert_eq!(img.at(49, 49), BG);
    // The dashed line down the lane.
    assert!((0..8).any(|y| img.at(50, y)[0] > 100), "dashes");
    // The value beside it, where the plain frame had none.
    let text = |im: &Image| (56..120).filter(|&x| (36..60).any(|y| im.at(x, y)[1] > 100 && im.at(x, y)[2] > 100)).count();
    assert!(text(&img) > 5 && text(&off) == 0);
    // Not over another lane: the pointer below the lane.
    r.set_prop("hoverY", Some(&json!(150)));
    let img = render(&g, &mut r, 200, 100, 1.0);
    assert_ne!(img.at(47, 50), fg);
}
#[test]
fn the_selected_annotation_gets_a_triangle_under_it() {
    let g = gpu_or_skip!();
    let mut src = fake(200.0, 1.0);
    src.spans = AnnSpans { spans: vec![span(40, 120, 2, false, &["55"])], min_len: 80, max_len: 80, probes: vec![] };
    let layout = json!([{ "kind": "decode", "y": 0, "height": 30, "decoder": "uart", "row": 0 }]);
    let mut r = renderer(&g, src, layout, 0.0);
    let plain = render(&g, &mut r, 200, 40, 1.0);
    r.set_prop("annMark", Some(&json!({ "decoder": "uart", "start": 40, "end": 120 })));
    let img = render(&g, &mut r, 200, 40, 1.0);
    // In the cursor color, at the box's middle on the lane's bottom: 1, 3, 5 pixels wide.
    assert_eq!(img.at(80, 26), GREEN);
    assert_eq!(img.at(79, 27), GREEN);
    assert!((78..=82).all(|x| img.at(x, 28) == GREEN));
    assert_ne!(img.at(79, 26), GREEN);
    assert_ne!(plain.at(80, 26), GREEN);
    // Another decoder's mark: none.
    r.set_prop("annMark", Some(&json!({ "decoder": "spi", "start": 40, "end": 120 })));
    let img = render(&g, &mut r, 200, 40, 1.0);
    assert_ne!(img.at(80, 26), GREEN);
}
