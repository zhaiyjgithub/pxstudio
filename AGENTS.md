# Agent Notes

PXStudio is the NSH rewrite of PXTOOL: a desktop app (macOS, Windows, Linux) for logic
analyzer and oscilloscope capture, waveform viewing, measurement and protocol decoding.

- Design: `../DSView/docs/nsh-ui-rewrite-design.md` (to be moved into `docs/` here).
- Reference app: `../DSView` (Qt). Treat it as read-only: it is the feature reference and the
  oracle for golden tests, not a place to make changes.

## Layout

| Path | What |
| --- | --- |
| `App.tsx`, `src/` | TSX app: shell, features, `src/ui/` design system, `src/store/` |
| `ext/pxstudio-core/` | Rust nshm: bridge to the C/C++ core (cxx), event pump, app/session state |
| `ext/pxstudio-wave/` | Rust nshm: `gpuView` waveform renderer (wgpu) |
| `core/` | C/C++ core imported from DSView: `libsigrok/`, `libsigrokdecode/` (C decoders only, no Python), `pxcore/` |
| `scripts/` | Packaging post-processing, golden data export, i18n conversion |

## Rules

- When importing upstream libsigrok source, replace the upstream file header with the
  DSView/PXTOOL copyright and GPL notice style used by nearby files.
- No Python anywhere: libsigrokdecode runs C decoder plugins only.
- NSH: follow the `nsh` and `nsh-design-guides` skills. The component library is
  [nsh-shadcn](https://github.com/caoxing9/nsh-shadcn) (`nsh add nsh-shadcn`). `src/ui/` re-exports
  the nsh-shadcn components the app uses and fills its gaps from `nsh/base` (DockArea, virtualized
  DataTable, title-bar MenuBar, NumberInput, Toolbar) with shadcn tokens and classes. Icons are Lucide from the
  `nsh-icon-lucide` nshm, listed in `src/ui/icons.ts` and drawn through `src/ui`'s `Icon` (never imported directly).
  Features import controls only from `src/ui/`, never from `nsh/base` or `nsh-shadcn` directly,
  and never write colors, radii or font sizes. Colors come from theme tokens (NSH default light/dark plus the app's waveform tokens).
  Every screen has a motion inventory in `DESIGN.md` before its code.
- Redesign, don't port: PXTOOL (the DSView repo) is the reference for features and behaviour, not
  for UI design. Where its UI is unreasonable (awkward flows, cluttered layouts, outdated controls,
  inconsistent behaviour), redesign it with nsh-shadcn components through `src/ui/`, following the
  NSH Design Guides, so it reads as a modern app. Record each redesign and its reason in `DESIGN.md`.
  Core and Rust APIs expose plain data and events, not dialog- or dock-shaped calls, so the UI is
  free to present them differently.
- State ownership: device, session, capture, traces, viewport and cursors live in Rust;
  TSX reads them through accessors and changes them through Rust methods.
- Look NSH APIs up in `.nsh/types`, the nsh crate sources at the pinned version (0.11) and the
  docs snapshot in `docs/nsh/` (start from `docs/nsh/llms.txt`); never write an API by analogy
  with another framework. Don't use WebFetch for nsh.dev (its domain check fails) or the
  `nsh-preview` MCP docs tool (it serves NSH 0.8, not 0.11). Build with the `nsh` CLI of the
  same version (0.11.1): an older CLI links a second, newer `nsh-core` (nsh #7410, fixed in 0.11.0).
- Windows: the core builds with clang-cl and Ninja against vcpkg's libraries (`vcpkg.json`,
  installed into `vcpkg_installed/`); `ext/pxstudio-core/build.rs` finds the tools and copies
  vcpkg's DLLs next to the programs, so no shell setup is needed. `core/compat/msvc/`
  supplies the POSIX headers the MSVC C runtime lacks. Keep new core code to POSIX calls those
  headers (or `_WIN32` branches) cover, and tests to paths from `App.tempDir()`, never `/tmp`.

## Commands

```sh
nsh check      # cargo check + tsc
nsh build      # treat every warning as a finding
nsh test       # cargo test + *.test.tsx headless
nsh run        # run the app
```
