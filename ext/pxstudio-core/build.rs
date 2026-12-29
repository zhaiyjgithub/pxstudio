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

    // 0. On Windows (MSVC) the tools and libraries are found here, not in the
    //    developer's shell: before the bridge, whose glue cc compiles with $CC.
    let windows = msvc.then(|| windows::Setup::find(&core_dir));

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
    let mut cmake_config = cmake::Config::new(&cpp_dir);
    if let Some(windows) = &windows {
        windows.configure(&mut cmake_config);
    }
    let dst = cmake_config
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

    // 7. Windows has no rpath: the programs built here (the app's hosts, the
    //    test runners) find glib and the rest next to themselves.
    if let Some(windows) = &windows {
        windows.copy_dlls(&out_dir);
    }
}

/// What the core builds with on Windows (MSVC), found without a prepared shell:
/// vcpkg's libraries (`vcpkg install` in the repository, README "Windows build"),
/// clang-cl (MSVC's cl cannot compile the decoders' GNU C), CMake and Ninja (on
/// `PATH`, else the copies Visual Studio ships). Each can be overridden by the
/// variable the tool itself reads: `VCPKG_INSTALLED_DIR` or `VCPKG_ROOT`,
/// `VCPKG_TARGET_TRIPLET`, `PKG_CONFIG`, `CC`/`CXX`, `CMAKE`, `CMAKE_GENERATOR`.
mod windows {
    use std::{
        env,
        path::{Path, PathBuf},
        process::Command,
    };

    pub struct Setup {
        /// vcpkg's prefix for the target: `<installed>/<triplet>`.
        prefix: PathBuf,
        pkg_config: PathBuf,
        /// Ninja, when this script picks the generator.
        ninja: Option<PathBuf>,
    }

    impl Setup {
        pub fn find(core_dir: &Path) -> Setup {
            for var in [
                "VCPKG_INSTALLED_DIR",
                "VCPKG_ROOT",
                "VCPKG_TARGET_TRIPLET",
                "PKG_CONFIG",
                "CC",
                "CXX",
                "CMAKE",
                "CMAKE_GENERATOR",
                "PATH",
            ] {
                println!("cargo:rerun-if-env-changed={var}");
            }
            let repo = core_dir.parent().expect("core/ is in the repository");
            let triplet = env::var("VCPKG_TARGET_TRIPLET").unwrap_or_else(|_| {
                let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
                    Ok("aarch64") => "arm64",
                    Ok("x86") => "x86",
                    _ => "x64",
                };
                format!("{arch}-windows")
            });
            let roots: Vec<PathBuf> = [
                env::var_os("VCPKG_INSTALLED_DIR").map(PathBuf::from),
                Some(repo.join("vcpkg_installed")),
                env::var_os("VCPKG_ROOT").map(|r| PathBuf::from(r).join("installed")),
            ]
            .into_iter()
            .flatten()
            .collect();
            let installed = roots
                .iter()
                .find(|r| r.join(&triplet).join("lib/pkgconfig/glib-2.0.pc").is_file())
                .unwrap_or_else(|| {
                    panic!(
                        "vcpkg's {triplet} libraries are not installed (looked in {roots:?}): run \
                         `vcpkg install --triplet {triplet}` in the repository (README, Windows build)"
                    )
                });
            let prefix = installed.join(&triplet);
            println!("cargo:rerun-if-changed={}", prefix.join("lib/pkgconfig").display());

            // pkgconf is a host tool: under the host triplet, which may differ.
            let pkg_config = env::var_os("PKG_CONFIG").map(PathBuf::from).unwrap_or_else(|| {
                std::fs::read_dir(installed)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.path().join("tools/pkgconf/pkgconf.exe"))
                    .find(|p| p.is_file())
                    .unwrap_or_else(|| panic!("no tools/pkgconf/pkgconf.exe under {}", installed.display()))
            });

            let vs = visual_studio();
            let vs_tool = |sub: &str| vs.as_ref().map(|v| v.join(sub)).filter(|p| p.is_file());
            let cmake_dir = "Common7/IDE/CommonExtensions/Microsoft/CMake";
            if env::var_os("CMAKE").is_none() && on_path("cmake.exe").is_none() {
                let cmake = vs_tool(&format!("{cmake_dir}/CMake/bin/cmake.exe"))
                    .expect("CMake: neither on PATH nor in Visual Studio (its C++ CMake tools)");
                set("CMAKE", &cmake);
            }
            let ninja = if env::var_os("CMAKE_GENERATOR").is_some() {
                None
            } else {
                Some(
                    on_path("ninja.exe")
                        .or_else(|| vs_tool(&format!("{cmake_dir}/Ninja/ninja.exe")))
                        .expect("Ninja: neither on PATH nor in Visual Studio (its C++ CMake tools)"),
                )
            };
            if env::var_os("CC").is_none() || env::var_os("CXX").is_none() {
                let program_files = env::var_os("ProgramFiles").map(PathBuf::from);
                let clang_cl = on_path("clang-cl.exe")
                    .or_else(|| program_files.map(|p| p.join("LLVM/bin/clang-cl.exe")).filter(|p| p.is_file()))
                    .or_else(|| vs_tool("VC/Tools/Llvm/x64/bin/clang-cl.exe"))
                    .expect("clang-cl: install LLVM (or Visual Studio's C++ Clang tools)");
                set("CC", &clang_cl);
                set("CXX", &clang_cl);
            }

            // For the pkg-config crate below and for CMake's pkg_check_modules,
            // which runs with this script's environment.
            set("PKG_CONFIG", &pkg_config);
            set("PKG_CONFIG_PATH", &prefix.join("lib/pkgconfig"));
            Setup { prefix, pkg_config, ninja }
        }

        pub fn configure(&self, config: &mut cmake::Config) {
            config
                .define("PKG_CONFIG_EXECUTABLE", &self.pkg_config)
                .define("CMAKE_PREFIX_PATH", &self.prefix);
            if let Some(ninja) = &self.ninja {
                config.generator("Ninja").define("CMAKE_MAKE_PROGRAM", ninja);
            }
        }

        /// Copies vcpkg's DLLs into the profile folder (the app's hosts) and its
        /// `deps` (`cargo test`'s programs), where Windows looks first.
        pub fn copy_dlls(&self, out_dir: &Path) {
            // OUT_DIR is <target>/<profile>/build/<crate>-<hash>/out, or
            // .../build/<crate>/<hash>/out in Cargo's newer build-dir layout.
            let Some(profile) = out_dir.ancestors().find(|a| a.file_name().is_some_and(|n| n == "build")).and_then(Path::parent)
            else {
                return;
            };
            let bin = self.prefix.join("bin");
            println!("cargo:rerun-if-changed={}", bin.display());
            let dlls: Vec<PathBuf> = std::fs::read_dir(&bin)
                .unwrap_or_else(|e| panic!("{}: {e}", bin.display()))
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("dll")))
                .collect();
            for dir in [profile.to_path_buf(), profile.join("deps")] {
                if std::fs::create_dir_all(&dir).is_err() {
                    continue;
                }
                for dll in &dlls {
                    let to = dir.join(dll.file_name().unwrap());
                    let stale = match (std::fs::metadata(dll), std::fs::metadata(&to)) {
                        (Ok(from), Ok(have)) => from.len() != have.len() || from.modified().ok() > have.modified().ok(),
                        _ => true,
                    };
                    // A program still running holds its copy: keep it, it is the same file.
                    if stale && std::fs::copy(dll, &to).is_err() {
                        println!("cargo:warning=could not copy {} to {}", dll.display(), dir.display());
                    }
                }
            }
        }
    }

    /// The newest Visual Studio with the C++ tools, by its own vswhere.
    fn visual_studio() -> Option<PathBuf> {
        let installer = PathBuf::from(env::var_os("ProgramFiles(x86)")?).join("Microsoft Visual Studio/Installer/vswhere.exe");
        let out = Command::new(installer)
            .args(["-latest", "-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64"])
            .args(["-property", "installationPath", "-utf8"])
            .output()
            .ok()?;
        let path = String::from_utf8(out.stdout).ok()?.lines().next()?.trim().to_owned();
        (!path.is_empty()).then(|| PathBuf::from(path))
    }

    fn on_path(program: &str) -> Option<PathBuf> {
        env::split_paths(&env::var_os("PATH")?).map(|d| d.join(program)).find(|p| p.is_file())
    }

    fn set(var: &str, value: &Path) {
        // SAFETY: the build script is single-threaded until cc and cmake run, after this.
        unsafe { env::set_var(var, value) };
    }
}
