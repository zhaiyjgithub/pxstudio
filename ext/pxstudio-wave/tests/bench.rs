//! Frame costs against design §9 (16 channels, a 1G-sample overview at
//! 60 fps; 100 MHz streaming without dropped frames), on the real core and
//! the real renderer, offscreen. Ignored by default (it captures gigabytes):
//!
//! ```sh
//! cargo test --release --test bench -- --ignored --nocapture
//! PXW_BENCH_SAMPLES=268435456 cargo test --release --test bench -- --ignored --nocapture
//! ```
//!
//! It prints, per scene, the CPU cost of a frame (`build`: queries and
//! geometry; `encode`: upload and draw calls) and the whole frame with the
//! GPU's work waited for (`frame`), as median / p95 / max in ms.
//!
//! Keep `PXW_BENCH_SAMPLES` at 268435456 or more: below the demo's 500 MB
//! memory-limit pattern, its random pattern at 1 GHz crashed the collect
//! thread (SIGBUS in a memmove) when this was written.

use std::time::{Duration, Instant};

use futures_executor::block_on;
use nsh_gpu::{GpuFrame, GpuFrameParts, GpuRenderer, wgpu};
use pxstudio_core::api;
use pxstudio_wave::Waveform;
use serde_json::json;

const CHANNELS: i32 = 16;
/// The waveform's width in points; at scale 2 it is 3200 pixels.
const WIDTH_PT: u32 = 1600;
const SCALE: f32 = 2.0;
const RULER: f32 = 24.0;
const LANE: f32 = 28.0;
const FRAMES: usize = 120;

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    view: wgpu::TextureView,
    size: (u32, u32),
}

fn gpu() -> Gpu {
    let instance = wgpu::Instance::default();
    let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .expect("adapter");
    eprintln!("adapter: {:?}", adapter.get_info().name);
    let (device, queue) = block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("device");
    let size = (WIDTH_PT * SCALE as u32, ((RULER + LANE * CHANNELS as f32) * SCALE) as u32);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    Gpu { device, queue, view, size }
}

/// One frame, submitted and waited for; its wall time.
fn frame(g: &Gpu, r: &mut Waveform) -> Duration {
    let started = Instant::now();
    let mut encoder = g.device.create_command_encoder(&Default::default());
    let mut events = Vec::new();
    {
        let mut frame = GpuFrame::new(GpuFrameParts::new(
            &g.device,
            &g.queue,
            &g.view,
            wgpu::TextureFormat::Bgra8Unorm,
            g.size,
            SCALE,
            Default::default(),
            &mut encoder,
            &mut events,
        ));
        r.render(&mut frame);
    }
    g.queue.submit(Some(encoder.finish()));
    g.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    started.elapsed()
}

fn renderer() -> Waveform {
    let mut r = Waveform::new();
    let lanes: Vec<_> = (0..CHANNELS)
        .map(|c| json!({ "kind": "logic", "channel": c, "y": RULER + LANE * c as f32, "height": LANE, "color": "#40c040ff" }))
        .collect();
    r.set_prop("layout", Some(&json!(lanes)));
    r.set_prop(
        "palette",
        Some(&json!({
            "waveBg": "#101010ff", "waveGrid": "#303030ff", "waveFg": "#c0c0c0ff",
            "cursor": "#00ff00ff", "trigger": "#ff00ffff", "selection": "#ffffff40",
            "decode": ["#ff8000ff"]
        })),
    );
    r.set_prop("ruler", Some(&json!(RULER)));
    r.set_prop("hoverX", Some(&json!(800)));
    r
}

struct Stats {
    build: Vec<f64>,
    encode: Vec<f64>,
    frame: Vec<f64>,
    rects: usize,
}

impl Stats {
    fn new() -> Self {
        Stats { build: vec![], encode: vec![], frame: vec![], rects: 0 }
    }
    fn add(&mut self, r: &Waveform, wall: Duration) {
        let s = r.last_stats();
        self.build.push(s.build_ms);
        self.encode.push(s.encode_ms);
        self.frame.push(wall.as_secs_f64() * 1000.0);
        self.rects = self.rects.max(s.rects);
    }
    fn print(&self, name: &str) {
        fn q(v: &[f64]) -> String {
            let mut v = v.to_vec();
            v.sort_by(f64::total_cmp);
            let at = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize];
            format!("{:6.2} / {:6.2} / {:6.2}", at(0.5), at(0.95), v[v.len() - 1])
        }
        eprintln!(
            "{name:<28} build {}   encode {}   frame {}   ({} frames, up to {} rects)",
            q(&self.build),
            q(&self.encode),
            q(&self.frame),
            self.frame.len(),
            self.rects
        );
    }
}

fn scene(g: &Gpu, r: &mut Waveform, name: &str) {
    // Two frames warm the caches (pipeline, glyphs), as a mounted view has.
    frame(g, r);
    frame(g, r);
    let mut s = Stats::new();
    for _ in 0..FRAMES {
        let wall = frame(g, r);
        s.add(r, wall);
    }
    s.print(name);
}

#[test]
#[ignore = "captures gigabytes; run with --ignored --release"]
fn frame_costs_against_the_performance_gate() {
    let samples: u64 = std::env::var("PXW_BENCH_SAMPLES").ok().and_then(|s| s.parse().ok()).unwrap_or(1 << 30);
    let g = gpu();
    let mut r = renderer();
    block_on(async {
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo");
        api::open_device(demo.id.clone()).await.unwrap();
        // The random pattern at this size is the demo's memory-limit
        // pattern: every channel toggles every 64 samples, an edge in
        // every column of an overview (the worst case for drawing).
        api::set_demo_pattern("random".into()).await.unwrap();
        api::set_sample_rate(1_000_000_000).await.unwrap();
        api::set_sample_limit(samples).await.unwrap();
        api::set_view_width(WIDTH_PT as i32).await.unwrap();


        // ---- a finished capture of `samples` samples ----
        let t = Instant::now();
        api::start_capture(false).await.unwrap();
        api::wait_for_capture(600_000).await.unwrap();
        let info = pxstudio_core::render::data_info().expect("idle core");
        eprintln!("captured {} samples x {CHANNELS} channels in {:.1} s", info.logic_samples, t.elapsed().as_secs_f64());
        assert!(info.logic_samples >= samples * 9 / 10, "{info:?}");

        api::zoom_fit().await.unwrap();
        scene(&g, &mut r, "overview (fit)");
        api::zoom(10.0, None).await.unwrap();
        scene(&g, &mut r, "zoomed in 10 steps");
        let view = api::zoom(30.0, None).await.unwrap();
        scene(&g, &mut r, &format!("zoom in ({:.2} spp)", view.samples_per_pixel));

        // ---- streaming: frames while a capture at 100 MHz appends ----
        api::set_sample_rate(100_000_000).await.unwrap();
        api::set_sample_limit(samples).await.unwrap();
        api::start_capture(false).await.unwrap();
        let mut s = Stats::new();
        let (mut busy, mut late) = (0usize, 0usize);
        let started = Instant::now();
        let mut next = Instant::now();
        let period = Duration::from_micros(16_667);
        let mut n = 0usize;
        while started.elapsed() < Duration::from_secs(8) {
            // Follow the data as it grows (outside the frame's time).
            if n % 30 == 0 {
                let _ = api::zoom_fit().await;
            }
            n += 1;
            let wall = frame(&g, &mut r);
            if r.animating() {
                busy += 1;
            }
            if wall > period {
                late += 1;
            }
            s.add(&r, wall);
            next += period;
            if let Some(wait) = next.checked_duration_since(Instant::now()) {
                std::thread::sleep(wait);
            } else {
                next = Instant::now();
            }
        }
        let info = pxstudio_core::render::data_info();
        s.print("streaming at 100 MHz");
        eprintln!(
            "streaming: {} frames in 8 s, {busy} frames found the core busy (kept the last frame), {late} over 16.7 ms; {:?} samples by then",
            s.frame.len(),
            info.map(|i| i.logic_samples).ok()
        );
        let _ = api::stop_capture().await;
    });
}
