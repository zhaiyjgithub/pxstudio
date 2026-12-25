//! PXStudio's bridge to the C/C++ core (`core/`), an nshm of its own
//! (`nsh.json` `"dependencies"`): what TSX imports from `pxstudio-core`.
//! Their TypeScript declarations are generated from these types into
//! `.nsh/types/pxstudio-core.d.ts`.
//!
//! Layers, bottom up: `ffi` (the cxx bridge over `cpp/bridge.cpp`, a thin
//! adapter over pxcore's `pv/api`), `core` (the core thread that owns
//! pxcore, and its event stream), `api` (async calls, usable without NSH;
//! the tests drive it), `pump` (core events into per-surface signals) and
//! `exports` (the NSH modules and class). `render` is the GPU renderer's
//! way in (`ext/pxstudio-wave`): sample data per column and a mirror of the
//! viewport, read from the render thread without the core thread;
//! `viewport` turns pointer input into view changes, coalesced.
//!
//! The MCP server (design §5.2) plugs in beside `exports`: its HTTP
//! transport calls the same `api` functions, so agents and the UI share
//! one session.

pub mod analysis;
pub mod api;
pub mod core;
pub mod error;
pub mod exports;
mod ffi;
pub mod log;
pub mod mcp;
pub mod model;
pub mod paths;
pub mod protocol_export;
pub mod pump;
pub mod render;
pub mod viewport;
pub mod ycursor;

use nsh_core::prelude::*;

/// What the nshm exports to TSX, imported from `pxstudio-core`.
#[native_module("pxstudio-core")]
fn native(registry: &mut Registry) {
    registry
        .module::<exports::App>()
        .module::<exports::Decoders>()
        .module::<mcp::exports::Mcp>()
        .class::<exports::Session>();
}
