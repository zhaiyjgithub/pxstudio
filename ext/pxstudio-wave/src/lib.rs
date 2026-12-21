//! PXStudio's waveform renderer (design §3.3, §5.2), an nshm of its own
//! (`nsh.json` `"dependencies"`): the GPU renderer TSX draws the waveform
//! with, `gpuView("pxstudio/waveform", …)`.
//!
//! It runs on NSH's render thread. Each frame it reads the viewport from
//! the core's mirror and asks the core for one column per pixel of each
//! lane (`pxstudio_core::render`, which never waits for the core thread),
//! builds rectangles for one instanced draw ([`scene`]) and labels for
//! glyphon ([`gpu`]). Between changes it draws nothing: the core wakes it
//! when the data, the view or the decoders change.

pub mod axis;
pub mod gpu;
pub mod props;
pub mod renderer;
pub mod ruler;
pub mod scene;
pub mod source;
pub mod spectrum;
pub mod xy;

use nsh_core::prelude::*;
use nsh_gpu::GpuRegistry;

pub use renderer::Waveform;

/// The renderer's name in TSX's `gpuView`.
pub const RENDERER: &str = "pxstudio/waveform";

/// What the nshm registers: the `pxstudio/waveform` GPU renderer.
#[native_module("pxstudio-wave")]
fn native(registry: &mut Registry) {
    registry.gpu_renderer(RENDERER, Waveform::new);
}
