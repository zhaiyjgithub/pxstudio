//! The GPU side: one instanced draw of every rectangle (or shape) of a
//! [`Scene`], then its labels with glyphon.

use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

use glyphon::{
    Attrs, Buffer, Cache, Color as TextColor, ColorMode, Family, FontSystem, Metrics, Resolution, Shaping,
    SwashCache, TextArea, TextAtlas, TextBounds, TextRenderer, Viewport,
};
use nsh_gpu::wgpu;

use crate::{
    props::Color,
    scene::{Align, Rect, Scene},
};

const SHADER: &str = r#"
struct Screen { size: vec2<f32>, pad: vec2<f32> };
@group(0) @binding(0) var<uniform> screen: Screen;

struct In {
    @builtin(vertex_index) corner: u32,
    @location(0) rect: vec4<f32>,
    @location(1) color: vec4<f32>,
    @location(2) shape: vec4<f32>,
};
struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    // Where in the rectangle (pixels from its top left), its size, and the shape.
    @location(1) local: vec2<f32>,
    @location(2) size: vec2<f32>,
    @location(3) shape: vec2<f32>,
};

@vertex fn vs(i: In) -> Out {
    let c = vec2<f32>(f32(i.corner & 1u), f32((i.corner >> 1u) & 1u));
    let p = i.rect.xy + c * i.rect.zw;
    var o: Out;
    o.position = vec4<f32>(p.x / screen.size.x * 2.0 - 1.0, 1.0 - p.y / screen.size.y * 2.0, 0.0, 1.0);
    o.color = i.color;
    o.local = c * i.rect.zw;
    o.size = i.rect.zw;
    o.shape = i.shape.xy;
    return o;
}

// Shapes (`shape.x`): 0 the rectangle; 1 a hexagon whose ends come to a point
// `shape.y` pixels in (a decoder annotation); 2 a rectangle with corners of
// radius `shape.y` (a dot, an instant annotation). Edges are antialiased by
// the distance to them.
@fragment fn fs(o: Out) -> @location(0) vec4<f32> {
    let kind = o.shape.x;
    if (kind < 0.5) {
        return o.color;
    }
    let p = o.local;
    let s = o.size;
    var d: f32;
    if (kind < 1.5) {
        let half = s.y * 0.5;
        let cap = max(o.shape.y, 0.001);
        let dx = min(p.x, s.x - p.x);
        let dy = abs(p.y - half);
        let slope = (half * dx - cap * dy) / sqrt(half * half + cap * cap);
        d = min(slope, half - dy);
    } else {
        let r = min(o.shape.y, min(s.x, s.y) * 0.5);
        let q = abs(p - s * 0.5) - (s * 0.5 - vec2<f32>(r, r));
        d = r - (length(max(q, vec2<f32>(0.0, 0.0))) + min(max(q.x, q.y), 0.0));
    }
    return o.color * clamp(d + 0.5, 0.0, 1.0);
}
"#;

/// System fonts, loaded once per process (slow: it scans the system).
fn fonts() -> &'static Mutex<FontSystem> {
    static FONTS: OnceLock<Mutex<FontSystem>> = OnceLock::new();
    FONTS.get_or_init(|| Mutex::new(FontSystem::new()))
}

struct Text {
    swash: SwashCache,
    viewport: Viewport,
    atlas: TextAtlas,
    renderer: TextRenderer,
    /// Shaped lines by text and size, kept while frames use them.
    buffers: HashMap<(String, u32), (Buffer, f32, bool)>,
}

/// Pipelines and buffers for one target format.
pub struct Gpu {
    format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    screen: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    instances: wgpu::Buffer,
    capacity: usize,
    text: Text,
}

impl Gpu {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("pxstudio-wave quads"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pxstudio-wave screen"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let screen = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("pxstudio-wave screen"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("pxstudio-wave screen"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: screen.as_entire_binding() }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pxstudio-wave quads"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("pxstudio-wave quads"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Rect>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let capacity = 4096;
        let instances = Self::instance_buffer(device, capacity);

        let cache = Cache::new(device);
        let viewport = Viewport::new(device, &cache);
        // The target holds sRGB-encoded values in a non-sRGB format, as CSS
        // colors: no linear conversion.
        let mut atlas = TextAtlas::with_color_mode(device, queue, &cache, format, ColorMode::Web);
        let renderer = TextRenderer::new(&mut atlas, device, wgpu::MultisampleState::default(), None);
        Gpu {
            format,
            pipeline,
            screen,
            bind_group,
            instances,
            capacity,
            text: Text { swash: SwashCache::new(), viewport, atlas, renderer, buffers: HashMap::new() },
        }
    }

    fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("pxstudio-wave rects"),
            size: (capacity * std::mem::size_of::<Rect>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// Clears `target` to `clear` and draws `scene` on it.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        (width, height): (u32, u32),
        clear: Color,
        scene: &Scene,
    ) {
        if scene.rects.len() > self.capacity {
            self.capacity = scene.rects.len().next_power_of_two();
            self.instances = Self::instance_buffer(device, self.capacity);
        }
        queue.write_buffer(&self.screen, 0, bytemuck::cast_slice(&[width as f32, height as f32, 0.0, 0.0]));
        if !scene.rects.is_empty() {
            queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&scene.rects));
        }
        let text_ready = self.prepare_text(device, queue, (width, height), scene);

        let [r, g, b, a] = clear.0;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("pxstudio-wave"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color { r: r as f64, g: g as f64, b: b as f64, a: a as f64 }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if !scene.rects.is_empty() {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            pass.draw(0..4, 0..scene.rects.len() as u32);
        }
        if text_ready {
            let _ = self.text.renderer.render(&self.text.atlas, &self.text.viewport, &mut pass);
        }
        drop(pass);
        self.text.atlas.trim();
    }

    /// Shapes and uploads the labels; false when there are none (or the
    /// fonts are busy in another renderer).
    fn prepare_text(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, (width, height): (u32, u32), scene: &Scene) -> bool {
        let text = &mut self.text;
        for entry in text.buffers.values_mut() {
            entry.2 = false;
        }
        if scene.labels.is_empty() {
            text.buffers.clear();
            return false;
        }
        let Ok(mut fonts) = fonts().lock() else { return false };
        for label in &scene.labels {
            let key = (label.text.clone(), label.size.to_bits());
            let entry = text.buffers.entry(key).or_insert_with(|| {
                let mut buffer = Buffer::new(&mut fonts, Metrics::new(label.size, (label.size * 1.25).ceil()));
                buffer.set_size(None, None);
                buffer.set_text(&label.text, &Attrs::new().family(Family::SansSerif), Shaping::Advanced, None);
                buffer.shape_until_scroll(&mut fonts, false);
                let w = buffer.layout_runs().map(|r| r.line_w).fold(0.0, f32::max);
                (buffer, w, true)
            });
            entry.2 = true;
        }
        text.buffers.retain(|_, e| e.2);
        text.viewport.update(queue, Resolution { width, height });
        let areas = scene.labels.iter().filter_map(|label| {
            let (buffer, w, _) = text.buffers.get(&(label.text.clone(), label.size.to_bits()))?;
            let left = match label.align {
                Align::Left => label.x,
                Align::Center => label.x - w / 2.0,
                Align::Right => label.x - w,
            };
            let [r, g, b, a] = label.color.straight_u8();
            Some(TextArea {
                buffer,
                left: left.round(),
                top: label.y,
                scale: 1.0,
                bounds: TextBounds {
                    left: label.clip_left.floor() as i32,
                    top: 0,
                    right: label.clip_right.ceil() as i32,
                    bottom: height as i32,
                },
                default_color: TextColor::rgba(r, g, b, a),
                custom_glyphs: &[],
            })
        });
        text.renderer
            .prepare(device, queue, &mut fonts, &mut text.atlas, &text.viewport, areas, &mut text.swash)
            .is_ok()
    }
}
