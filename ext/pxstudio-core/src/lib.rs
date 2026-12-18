//! PXStudio's bridge to the C/C++ core (`core/`), an nshm of its own
//! (`nsh.json` `"dependencies"`): what TSX imports from `pxstudio-core`.
//! Their TypeScript declarations are generated from these types into
//! `.nsh/types/pxstudio-core.d.ts`.
//!
//! Layers, bottom up: `ffi` (the cxx bridge over `cpp/bridge.cpp`, a thin
//! adapter over pxcore's `pv/api`), `core` (the core thread that owns
//! pxcore, and its event stream), `api` (async calls, usable without NSH;
//! the tests drive it), `pump` (core events into per-surface signals) and
//! `exports` (the NSH modules and class).
//!
//! The MCP server (design §5.2) plugs in beside `exports`: its HTTP
//! transport calls the same `api` functions, so agents and the UI share
//! one session.

pub mod api;
pub mod core;
pub mod error;
pub mod exports;
mod ffi;
pub mod model;
pub mod paths;
pub mod pump;

use nsh_core::prelude::*;

/// What the nshm exports to TSX, imported from `pxstudio-core`.
#[native_module("pxstudio-core")]
fn native(registry: &mut Registry) {
    registry
        .module::<exports::App>()
        .module::<exports::Decoders>()
        .class::<exports::Session>();
}
