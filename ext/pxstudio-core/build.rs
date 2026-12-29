//! Builds the C/C++ core (`core/`: common, libsigrok, libsigrokdecode, the C
//! decoder plugins and pxcore) and the bridge adapter (`cpp/`) through CMake,
//! compiles the `cxx` glue, and links everything into whatever links this
//! crate (the NSH hosts, the headless test runner, `cargo test`).
//!
//! Paths come from CMake and pkg-config; nothing here names a Homebrew or
//! distribution prefix. Set `CMAKE_PREFIX_PATH` and
//! `PKG_CONFIG_PATH` when the dependencies are somewhere CMake and
//! pkg-config do not look by default.
//!
//! The C decoder plugins are runtime files (`dlopen`ed from
//! `<lib dir>/c_decoders`). For development and test runs the crate is told
//! where CMake put them (`PXSTUDIO_DEV_LIB_DIR`) and where `core/resources`
//! is (`PXSTUDIO_DEV_RESOURCE_DIR`); `src/paths.rs` resolves them at run
//! time. Copying them into a packaged app is P6's job.

use std::{
    env,
    path::{Path, PathBuf},
};

/// The crate's own folder, also when nsh builds it retargeted
/// (docs/nsh/docs/nshm.md, "Build scripts").
fn crate_dir() -> PathBuf {
    let manifest = env::var("CARGO_MANIFEST_DIR").unwrap();
    match std::fs::read_to_string(format!("{manifest}/nsh-source-dir")) {
        Ok(dir) => {
            println!("cargo:rerun-if-changed={manifest}/nsh-source-dir");
            PathBuf::from(dir.trim())
        }
        Err(_) => PathBuf::from(manifest),
    }
}

fn rerun_if_changed_tree(dir: &Path) {
    println!("cargo:rerun-if-changed={}", dir.display());
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || name == "build" || name == "target" {
            continue;
        }
        if path.is_dir() {
            rerun_if_changed_tree(&path);
        } else if matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("c" | "cpp" | "h" | "hpp" | "txt" | "cmake" | "in")
        ) {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
}

fn main() {
    let crate_dir = crate_dir();
    let core_dir = crate_dir.join("../../core").canonicalize().expect(
        "core/ is two levels above ext/pxstudio-core (the pxstudio repository layout)",
    );
    // On Windows canonicalize() returns a `\\?\` verbatim path, which CMake's file(GLOB)
    // cannot match; hand CMake the plain drive path.
    let core_dir = match core_dir.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(plain) => std::path::PathBuf::from(plain),
        None => core_dir,
    };
    let cpp_dir = crate_dir.join("cpp");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let msvc = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");

    println!("cargo:rerun-if-changed={}", crate_dir.join("src/ffi.rs").display());
    println!("cargo:rerun-if-env-changed=CMAKE_PREFIX_PATH");
    println!("cargo:rerun-if-env-changed=PKG_CONFIG_PATH");
    rerun_if_changed_tree(&cpp_dir);
    for sub in ["CMakeLists.txt", "common", "libsigrok", "libsigrokdecode", "pxcore"] {
        let path = core_dir.join(sub);
        if path.is_dir() {
            rerun_if_changed_tree(&path);
        } else {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }

    // 1. The cxx bridge: generates `pxstudio-core/src/ffi.rs.h` and
    //    `rust/cxx.h` under OUT_DIR/cxxbridge/include, which the adapter
    //    (built by CMake below) includes.
    //    cxx reads `src/ffi.rs` from the working directory, which Cargo sets to the
    //    generated manifest's folder in a retargeted build; work from the crate.
    env::set_current_dir(&crate_dir).expect("enter the crate folder");
    let mut glue = cxx_build::bridge("src/ffi.rs");
    let cxx_include = out_dir.join("cxxbridge/include");

    // 2. core/ + cpp/ through CMake. The adapter target depends on pxcore
    //    and the C decoder plugins, so building it builds those.
    let dst = cmake::Config::new(&cpp_dir)
        .define("PXCORE_SOURCE_DIR", &core_dir)
        .define("PXBRIDGE_CXX_INCLUDE", &cxx_include)
        .define("PXBRIDGE_HEADER_DIR", &cpp_dir)
        .define("PXCORE_BUILD_TESTS", "OFF")
        .define("PXCORE_SIGROKDECODE_SHARED", "OFF")
        // The core runs optimized in every Cargo profile; a debug pxcore
        // makes captures and decodes needlessly slow in tests.
        .profile("RelWithDebInfo")
        .build_target("pxbridge")
        .build();
    let build_dir = dst.join("build");
    let lib_dir = build_dir.join("lib");

    // 3. The glue itself. Its archive is listed before the CMake archives
    //    so single-pass linkers (GNU ld) resolve glue -> adapter -> core.
    glue.include(&cpp_dir)
        .std("c++17")
        .flag_if_supported("-Wno-unused-parameter");
    if msvc {
        // cxx's glue needs C++ exceptions; cc does not turn them on for clang-cl.
        glue.flag("/EHsc");
    }
    glue.compile("pxstudio-core-cxx");

    // 4. The core's static archives, dependents first.
    println!("cargo:rustc-link-search=native={}", lib_dir.display());
    // MSVC multi-config generators put archives in a per-config folder.
    for config in ["RelWithDebInfo", "Release", "Debug"] {
        let sub = lib_dir.join(config);
        if sub.is_dir() {
            println!("cargo:rustc-link-search=native={}", sub.display());
        }
    }
    for lib in ["pxbridge", "pxcore", "sigrok", "sigrokdecode", "common"] {
        println!("cargo:rustc-link-lib=static={lib}");
    }

    // 5. What the core links dynamically: the same pkg-config modules
    //    core/CMakeLists.txt uses.
    for module in ["glib-2.0", "libusb-1.0", "zlib", "fftw3"] {
        pkg_config::Config::new()
            .cargo_metadata(true)
            .probe(module)
            .unwrap_or_else(|e| panic!("pkg-config could not find {module}: {e}"));
    }

    // 6. Where the runtime files are in development and test runs.
    println!("cargo:rustc-env=PXSTUDIO_DEV_LIB_DIR={}", lib_dir.display());
    println!(
        "cargo:rustc-env=PXSTUDIO_DEV_RESOURCE_DIR={}",
        core_dir.join("resources").display()
    );
    // For crates that build on this one (`links = "pxcore"`).
    println!("cargo:lib_dir={}", lib_dir.display());
}
