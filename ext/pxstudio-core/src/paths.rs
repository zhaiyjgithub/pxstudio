//! Where the core's runtime files are.
//!
//! In development and test runs they are where the build put them
//! (`build.rs`: `PXSTUDIO_DEV_LIB_DIR`, `PXSTUDIO_DEV_RESOURCE_DIR`).
//! `PXSTUDIO_LIB_DIR` and `PXSTUDIO_RESOURCE_DIR` override them at run time.
//!
//! # Packaging (P6)
//!
//! A packaged app copies `<lib dir>/c_decoders/*` and `core/resources/{demo,res}`
//! next to its executable, and this module looks there before the development
//! paths (docs/packaging.md):
//!
//! - macOS: `Contents/Frameworks/c_decoders`, `Contents/Resources/{demo,res}`
//!   (`<exe>/../Frameworks`, `<exe>/../Resources`); the plugins' install names are fixed.
//! - Windows: `<exe dir>\c_decoders`, `<exe dir>\resources\{demo,res}`.

use std::path::{Path, PathBuf};

/// The folder whose `c_decoders/` holds the C decoder plugins.
pub fn lib_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("PXSTUDIO_LIB_DIR") {
        return PathBuf::from(dir);
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|exe| packaged(&exe, Packaged::Lib)) {
        return dir;
    }
    PathBuf::from(env!("PXSTUDIO_DEV_LIB_DIR"))
}

/// `core/resources`: demo data and firmware.
pub fn resource_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("PXSTUDIO_RESOURCE_DIR") {
        return PathBuf::from(dir);
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|exe| packaged(&exe, Packaged::Resources)) {
        return dir;
    }
    PathBuf::from(env!("PXSTUDIO_DEV_RESOURCE_DIR"))
}

#[derive(Clone, Copy)]
enum Packaged {
    /// The folder holding `c_decoders/`.
    Lib,
    /// The folder holding `demo/` and `res/`.
    Resources,
}

/// The packaged folder of `what` for the executable `exe`, when the package has it:
/// the macOS bundle's (`<exe>/../Frameworks`, `<exe>/../Resources`) or the Windows
/// package's (`<exe dir>`, `<exe dir>/resources`), each recognized by what it holds.
fn packaged(exe: &Path, what: Packaged) -> Option<PathBuf> {
    let exe_dir = exe.parent()?;
    let (candidates, marker) = match what {
        Packaged::Lib => ([exe_dir.parent().map(|c| c.join("Frameworks")), Some(exe_dir.to_path_buf())], "c_decoders"),
        Packaged::Resources => ([exe_dir.parent().map(|c| c.join("Resources")), Some(exe_dir.join("resources"))], "demo"),
    };
    candidates.into_iter().flatten().find(|dir| dir.join(marker).is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str, dirs: &[&str]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("pxstudio-paths-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in dirs {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        root
    }

    #[test]
    fn a_macos_bundle_has_frameworks_and_resources_beside_macos() {
        let app = tree("mac", &["Contents/MacOS", "Contents/Frameworks/c_decoders", "Contents/Resources/demo"]);
        let exe = app.join("Contents/MacOS/PXStudio");
        assert_eq!(packaged(&exe, Packaged::Lib), Some(app.join("Contents/Frameworks")));
        assert_eq!(packaged(&exe, Packaged::Resources), Some(app.join("Contents/Resources")));
        let _ = std::fs::remove_dir_all(app);
    }

    #[test]
    fn a_windows_package_has_them_next_to_the_executable() {
        let dir = tree("win", &["PXStudio/c_decoders", "PXStudio/resources/demo"]);
        let exe = dir.join("PXStudio").join("PXStudio.exe");
        assert_eq!(packaged(&exe, Packaged::Lib), Some(dir.join("PXStudio")));
        assert_eq!(packaged(&exe, Packaged::Resources), Some(dir.join("PXStudio").join("resources")));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_development_build_has_neither() {
        let dir = tree("dev", &["target/debug"]);
        let exe = dir.join("target/debug/host.exe");
        assert_eq!(packaged(&exe, Packaged::Lib), None);
        assert_eq!(packaged(&exe, Packaged::Resources), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
