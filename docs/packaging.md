# Packaging PXStudio

Status: macOS and Windows are built and verified ([Windows](#windows)). Linux is not built yet ([gaps](#linux)).
Design reference: `docs/nsh-ui-rewrite-design.md` §5.4–5.5 in the DSView repository.

## Build and post-process (macOS)

```sh
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="$HOME/.cargo-targets/<your-worktree>"   # see DESIGN.md, parallel worktrees
scripts/package-macos.sh            # -> .nsh/out/PXStudio.app
scripts/verify-macos.sh             # launches a copy and checks it
```

`scripts/package-macos.sh` does everything in order:

1. `nsh package App.tsx --target macos` (unsigned; the script signs once, at the end). It rebuilds the
   app each time, because step 4 edits the executable's load commands and cannot run twice over one package.
2. Copies the C decoder plugins (`*_c.so`, 215 files) from the core build (`<CARGO_TARGET_DIR>/runner/build/.../lib/c_decoders`,
   or `PXSTUDIO_DECODER_DIR`) into `Contents/Frameworks/c_decoders/`.
3. Copies `core/resources/{demo,res}` (demo data, firmware `.fw`/`.bin`, default `.dsc`/`.pxc`) into `Contents/Resources/`.
4. Bundles every non-system library the executable and the plugins load, and their dependencies, recursively, into
   `Contents/Frameworks/`: glib, intl, pcre2, libusb and fftw3. Each gets the install name `@rpath/<name>`, every reference to it becomes
   `@rpath/<name>`, and each file gets the rpath that reaches `Frameworks/` (`@executable_path/../Frameworks` for the
   executable, `@loader_path/..` for plugins, `@loader_path` for libraries). The script fails if any reference
   or rpath still names another place than the system or the bundle.
5. Signs inside-out (libraries, plugins, then the app with `--deep`) and runs
   `codesign --verify --deep --strict`.

Why each part is there:

| Part | Why |
| --- | --- |
| `Frameworks/c_decoders` | `libsigrokdecode` `dlopen`s the plugins at run time; `src/paths.rs` looks in `<exe>/../Frameworks/c_decoders` before the compile-time development path. |
| `Resources/demo`, `Resources/res` | Demo data and the firmware/bitstreams the drivers upload to the DSLogic and DSCope devices; `paths.rs` looks for `<exe>/../Resources/demo`. |
| Homebrew libraries | The core links glib (with intl and pcre2), libusb and fftw3 dynamically. Without them the app does not start on another Mac. |

Environment of `package-macos.sh`: `PXSTUDIO_SIGN_IDENTITY` (default `-`, ad hoc), `PXSTUDIO_ENTITLEMENTS`,
`PXSTUDIO_DECODER_DIR`, `PXSTUDIO_ARCH` (passed to `--arch`), `CARGO_TARGET_DIR`. `--out DIR` changes the output folder.

`nsh.json` carries the packaging metadata: `icon` (`assets/icon.png`, 1024×1024, converted from DSView's `PXTOOL.icns`
with `sips`) and `fileTypes` (`.dsl`, so Finder opens captures in PXStudio; the files reach the app as `openFiles`).
nsh turns `icon` into `AppIcon.icns`: the artwork inset on a transparent canvas. macOS 26 and later treat that as a
legacy icon and shrink it onto a grey plate in the Dock (`nsh run` is not affected: it sets the PNG at run time).
`package-macos.sh` therefore also compiles `assets/AppIcon.icon` (an Icon Composer bundle: a white fill and
`Assets/logo.png`, the white plate of `icon.png` cropped full bleed, no specular, no shadow) with Xcode's `actool`
into `Resources/Assets.car` and sets `CFBundleIconName` to `AppIcon`; macOS 14 and 15 keep using `AppIcon.icns`.
Packaging needs Xcode 26 or later for this. When `icon.png` changes, regenerate the layer:
`sips -c 824 824 --cropOffset 100 100 assets/icon.png --out /tmp/plate.png && sips -z 1024 1024 /tmp/plate.png --out assets/AppIcon.icon/Assets/logo.png`.
The name and the bundle id were already set.

## Sign

Default is ad hoc, enough to run on the Mac that built it and for `codesign --verify --deep --strict`.

For distribution:

```sh
PXSTUDIO_SIGN_IDENTITY="Developer ID Application: Example Inc (ABCDE12345)" scripts/package-macos.sh
```

This signs every library and plugin with the identity, Hardened Runtime (`--options runtime`) and a secure timestamp.
Because everything inside is signed with one Team ID, library validation accepts the plugins, and the app needs
no entitlements: it is not sandboxed (libusb uses IOKit directly, so `com.apple.security.device.usb` is not needed),
runs no JIT (the app's JavaScript is QuickJS bytecode) and loads no unsigned code.

Checked with an ad hoc signature plus Hardened Runtime (no Team ID): the app does not start (`dyld: Library not loaded ...
code signature not valid for use in process`) until it has `com.apple.security.cs.disable-library-validation`; with it,
the self-test passes. If a Developer ID build ever fails the same way, pass that entitlement:

```sh
PXSTUDIO_ENTITLEMENTS=my.entitlements PXSTUDIO_SIGN_IDENTITY="Developer ID Application: ..." scripts/package-macos.sh
```

(a plist with `com.apple.security.cs.disable-library-validation` set to `true`). Not verified with a real identity: none is available here.

## Verify

`scripts/verify-macos.sh [PXStudio.app]` checks:

- `otool -L` of the executable, every library and every plugin: only `/System`, `/usr/lib` and `@rpath` names.
- `codesign --verify --deep --strict` and the presence of `Frameworks/c_decoders`, `Resources/demo`, `Resources/res`.
- A copy of the app in a temporary folder, run with `env -i` (empty environment, throwaway `HOME`) and
  `DYLD_PRINT_LIBRARIES=1`, then once more through `open` (LaunchServices). The app runs its own self-test
  (`--pxstudio-selftest`, `src/shell/selftest.ts`): wait for the core, find the demo device, run one capture, add
  `uart_c` and `i2c_c`, wait for the decoders, print one `PXSTUDIO-SELFTEST {json}` line and quit. The script
  reads that line and the list of loaded images: nothing may load from `/opt/homebrew`, `/usr/local` or the repository,
  and `uart_c.so` and glib must come from the bundle.

`DYLD_PRINT_LIBRARIES` is ignored by a Hardened Runtime build, so the image-list checks need an ad hoc build (the
default); the self-test line is checked in both runs. NSH has no way to drive a packaged app (`nsh test --target` and
`--attach` act on development hosts), so the check mode is part of the app. Without the flag it does nothing.

The bundle is 67 MB (`du -sh`; the decoder plugins are 13 MB of it). `pxcore` no longer uses Qt, so QtCore and
ICU (about 45 MB) are not bundled; the ctest `pxcore_no_qt` fails if a core binary links Qt, ICU or libpython.

## Notarize (not run: needs credentials)

After a Developer ID build:

```sh
ditto -c -k --keepParent .nsh/out/PXStudio.app PXStudio.zip
xcrun notarytool submit PXStudio.zip --keychain-profile "<profile>" --wait
xcrun stapler staple .nsh/out/PXStudio.app
spctl --assess --type execute --verbose .nsh/out/PXStudio.app
```

`<profile>` is created once with `xcrun notarytool store-credentials`. Archive again after stapling for the download.

## Universal (Intel and Apple silicon)

Not feasible on this machine: only `aarch64-apple-darwin` is installed in rustup and Homebrew here is arm64-only
(`/opt/homebrew`), so there are no x86_64 glib, libusb or fftw to link or bundle. A universal build needs
`rustup target add x86_64-apple-darwin`, a second (Intel or Rosetta) Homebrew prefix, CMake builds of the core for both
architectures, and `lipo` on every bundled library and plugin. `PXSTUDIO_ARCH=x86_64` or `universal` is passed through to
`nsh package` but the library step handles this Mac's architecture only.

## Windows

Needs what building on Windows needs (README, Windows build: Visual Studio's C++ tools, LLVM, `vcpkg install`), plus
[Inno Setup 6](https://jrsoftware.org/isinfo.php) for the installer (`winget install JRSoftware.InnoSetup`).

```powershell
scripts\package-windows.ps1     # -> .nsh\out\PXStudio\, PXStudio.zip, PXStudio-setup.exe
scripts\verify-windows.ps1      # checks the folder and runs a copy's self-test
```

`scripts\package-windows.ps1` (`-SkipPackage` reuses the last `nsh package`):

1. `nsh package App.tsx --target windows`: the executable, `nsh\` (the compiled TSX), the zip and `PXStudio.iss`.
2. Copies the C decoder plugins (`*_c.dll`, 215) from the release runner's core build
   (`<CARGO_TARGET_DIR or target>\runner\build\pxstudio-core\<hash>\out\build\lib\c_decoders`, or `PXSTUDIO_DECODER_DIR`)
   into `c_decoders\`.
3. Copies `core\resources\{demo,res}` into `resources\`.
4. Copies the DLLs the executable and the plugins import from vcpkg (`vcpkg_installed\x64-windows\bin`), and theirs,
   next to the executable: glib, intl, iconv, pcre2, libusb, zlib and fftw3. Windows looks for a program's DLLs
   in its own folder first; a plugin loaded by path finds them there too.
5. Adds `c_decoders` and `resources` to the script's `[InstallDelete]`, so an upgrade replaces them, and compiles
   `PXStudio-setup.exe` and `PXStudio.zip` again with everything in them.

`src/paths.rs` looks for `c_decoders\` and `resources\demo` next to the executable before the development paths.

The installer is nsh's: no administrator rights, installs for the current user into `%LOCALAPPDATA%\Programs\PXStudio`,
a Start menu entry, an entry in Installed apps that uninstalls it, and the next version's installer upgrades in place.
The package is 91 MB unpacked (the plugins are 6 MB of it, the DLLs next to the executable 26 MB); the installer is 26 MB
and the zip 37 MB.

`scripts\verify-windows.ps1 [-Package <folder>]` checks:

- the parts (`PXStudio.exe`, `c_decoders\`, `resources\demo`, `resources\res`, `nsh\bundle.nshc`);
- that every DLL the executable, the bundled DLLs and the plugins import (`llvm-readobj --coff-imports`) is in the
  package or in Windows;
- a copy of the package in a new `%TEMP%\pxstudio-verify-*` folder, run with `PATH` set to Windows' folders only and
  `--pxstudio-selftest` (as on macOS): its `PXSTUDIO-SELFTEST` line, read from the app's log
  (`%APPDATA%\com.pxlogic.pxstudio\logs\app.log`; a packaged app logs there, not to the console), must be `"ok":true`,
  and every module the process loads must be the copy's or Windows'. Quit PXStudio first: `singleInstance` would
  hand the launch to the running one.

Checked here: the folder, and an installation by `PXStudio-setup.exe /VERYSILENT /CURRENTUSER /DIR=...` (281 files),
pass every check (demo device capture, 215 plugins, `uart_c` and `i2c_c` decode); the silent uninstaller removes the
folder and the Installed apps entry.

Not done:

- **USB driver.** The DSLogic, DSCope and PXLogic are opened through libusb, which needs Windows' WinUSB driver bound to
  the device. Windows does that by itself only when the device's firmware reports a WinUSB compatible ID (Microsoft OS
  descriptors); otherwise the device shows as an unknown device until a driver package (an `.inf` and a signed `.cat`
  naming its VID/PID) is installed, as DSView's installer does. nsh's installer installs no drivers. Whether these
  devices need one is not checked yet; on a PC where DSView or PXTOOL installed it, PXStudio uses it as is, and for
  testing [Zadig](https://zadig.akeo.ie/) can bind WinUSB to the device. The demo device needs nothing.
- **Signing.** The executable and the installer are not signed, so SmartScreen warns on the first run ("More info",
  "Run anyway"). Sign both with `signtool` and a code-signing certificate for distribution.
- **ARM64.** Only x64 is built (`vcpkg_installed\x64-windows`).

## Linux

Not built here. Next steps:

- **Linux**: `nsh package App.tsx --target linux` (directory and `.tar.gz`). Bundle the shared objects with an `$ORIGIN`
  rpath (`patchelf`), plugins as `c_decoders/*.so`, resources next to the binary, and install `DreamSourceLab.rules`
  (already in `core/resources`) into udev; decide between a bundled glibc-compatible build and an AppImage.
