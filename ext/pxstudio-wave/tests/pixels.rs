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
    source::{AnalogColumns, AnnSpan, Busy, LogicColumns, MathColumns, RenderView, Source, column},
};
use serde_json::json;

/// Square waves: channel `c` toggles every `half[c]` samples, low first.
/// Annotations: `spans`, by decoder row.
#[derive(Clone)]
struct Fake {
    view: Arc<Mutex<RenderView>>,
    half: Vec<u64>,
    samples: u64,
    spans: Vec<AnnSpan>,
    busy: Arc<AtomicBool>,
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
    fn decode_spans(&self, decoder: &str, _row: i32, _s: f64, _spc: f64, _c: u32, _m: u32) -> Result<Option<Vec<AnnSpan>>, Busy> {
        Ok((decoder == "uart").then(|| self.spans.clone()))
    }
    fn on_change(&self, _wake: Box<dyn Fn() + Send + Sync>) -> Box<dyn Send> {
        Box::new(())
    }
}

fn fake(width: f64, spp: f64) -> Fake {
    Fake {
        view: Arc::new(Mutex::new(RenderView {
            width,
            samples_per_point: spp,
            offset_samples: 0.0,
            cursors: vec![],
            trigger: None,
        })),
        half: vec![25, 10],
        samples: 1_000_000,
        spans: vec![],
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
        "decode": ["#ff8000ff", "#808000ff", "#0000ffff", "#00ffffff", "#ff0080ff", "#8000ffff", "#80ff00ff", "#ffff00ff"]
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
    assert_eq!(img.columns(100, GREEN), vec![150]);
    assert_eq!(img.columns(100, MAGENTA), vec![250]);
    // The cursor's flag in the ruler, and the ruler's labels.
    assert_eq!(img.at(144, 15), GREEN);
    let lit = (0..90).filter(|&x| (2..20).any(|y| img.at(x, y) != BG && img.at(x, y) != GREEN)).count();
    assert!(lit > 5, "the ruler's text drew nothing ({lit} columns)");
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
fn decode_boxes_use_the_decode_colors() {
    let g = gpu_or_skip!();
    let mut src = fake(200.0, 1.0);
    src.spans = vec![
        AnnSpan { start: 40, end: 119, class: 2, dense: false, texts: vec!["Data 0x55".into(), "55".into()] },
        AnnSpan { start: 150, end: 170, class: 7, dense: true, texts: vec![] },
    ];
    let layout = json!([{ "kind": "decode", "y": 0, "height": 30, "decoder": "uart", "row": 0 }]);
    let mut r = renderer(&g, src, layout, 0.0);
    let img = render(&g, &mut r, 200, 40, 1.0);
    // The box's edges in decode-3 (class 2), its fill a tint of it.
    assert_eq!(img.at(40, 15), BLUE);
    assert_eq!(img.at(119, 15), BLUE);
    assert_eq!(img.at(39, 15), BG);
    let fill = img.at(50, 6);
    assert!(fill[2] > 40 && fill[2] < 120 && fill[0] < 40, "{fill:?}");
    // Its text, centred.
    let text = (60..100).filter(|&x| (8..22).any(|y| { let p = img.at(x, y); p[0] > 100 && p[1] > 100 })).count();
    assert!(text > 5, "no annotation text");
    // A dense run: a solid band of decode-8 (class 7).
    assert_eq!(img.at(160, 15), [255, 255, 0, 255]);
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
