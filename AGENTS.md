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
  DataTable, title-bar MenuBar, NumberInput, extra Lucide icons) with shadcn tokens and classes.
  Features import controls only from `src/ui/`, never from `nsh/base` or `nsh-shadcn` directly,
  and never write colors, radii or font sizes. Colors come from theme tokens (NSH default light/dark plus the app's waveform tokens).
  Every screen has a motion inventory in `DESIGN.md` before its code.
- State ownership: device, session, capture, traces, viewport and cursors live in Rust;
  TSX reads them through accessors and changes them through Rust methods.
- Look NSH APIs up in `.nsh/types` and the nsh crate sources at the pinned version (0.10);
  never write an API by analogy with another framework.

## Commands

```sh
nsh check      # cargo check + tsc
nsh build      # treat every warning as a finding
nsh test       # cargo test + *.test.tsx headless
nsh run        # run the app
```
