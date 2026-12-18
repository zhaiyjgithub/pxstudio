//! Where the core's runtime files are.
//!
//! In development and test runs they are where the build put them
//! (`build.rs`: `PXSTUDIO_DEV_LIB_DIR`, `PXSTUDIO_DEV_RESOURCE_DIR`).
//! `PXSTUDIO_LIB_DIR` and `PXSTUDIO_RESOURCE_DIR` override them at run time.
//!
//! # Packaging (P6)
//!
//! A packaged app copies `<lib dir>/c_decoders/*` and `core/resources/{demo,res}`
//! into the bundle (macOS: `Contents/Frameworks/c_decoders`,
//! `Contents/Resources`), fixes the plugins' install names, and this module
//! looks there, relative to the executable, before the development paths.

use std::path::PathBuf;

/// The folder whose `c_decoders/` holds the C decoder plugins.
pub fn lib_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("PXSTUDIO_LIB_DIR") {
        return PathBuf::from(dir);
    }
    if let Some(dir) = bundled("Frameworks", "c_decoders") {
        return dir;
    }
    PathBuf::from(env!("PXSTUDIO_DEV_LIB_DIR"))
}

/// `core/resources`: demo data and firmware.
pub fn resource_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("PXSTUDIO_RESOURCE_DIR") {
        return PathBuf::from(dir);
    }
    if let Some(dir) = bundled("Resources", "demo") {
        return dir;
    }
    PathBuf::from(env!("PXSTUDIO_DEV_RESOURCE_DIR"))
}

/// `<exe>/../<folder>` when it has `marker` in it (a macOS bundle).
fn bundled(folder: &str, marker: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.parent()?.join(folder);
    dir.join(marker).exists().then_some(dir)
}
