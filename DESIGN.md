# PXStudio design notes

PXTOOL (the DSView repo) is the reference for features and behaviour, not for UI design. This
file records each UI redesign and its reason, and every screen's motion inventory before its
code (see AGENTS.md).

## Redesign backlog

Problems found in PXTOOL's UI while splitting the core (P1). Each becomes a redesign entry below
when its screen is built.

| PXTOOL UI | Problem | Direction | Core support |
|---|---|---|---|
| Decoder options modal | Reopened itself while required channels were missing | Inline decoder panel (Sheet or side panel) with a missing-channel state | `DecoderLoadResult.missing_channels`, `check_required_probes()` |
| Protocol dock | Per-decoder rows built inside the dock; C/Py labels appended to names | List driven by session data | `get_decode_signals()` |
| Sampling toolbar timebase knob | The toolbar widget owned DSO zoom | A control bound to the viewport state | `ViewState::hori_knob` |
| Device error popups ("Device is busy", "No channels enabled") | Modal dialogs for transient errors | Toasts or inline banners | `IMessageSink::post_message(level, text)` |
| Save / export dialogs | Format choice mixed with history | Native file dialog plus a format selector | `MakeSaveFile()` / `MakeExportFile()` give default names only |
| Measurement readout | Hover strings, not machine-readable | Measurement card from numeric values | `Measure`, `SessionService::get_measurements` (s, Hz, %) |
| Theme handling | ThemeManager drove QSS and token colours from the core | NSH theme system only (default light/dark + waveform tokens) | Theme id in `AppConfig` |
| Font sizing | Screen-DPI font sizing lived in AppConfig | NSH type scale and system font size | None needed |

## Redesigns

None yet.

## Bridge surface (P2)

`pxstudio-core` exports plain data and events, not dialog- or dock-shaped calls, so the backlog's
directions have their data ready:

- Session state is accessors Rust keeps (`capture`, `sampleConfig`, `traces`, `viewState`,
  `decoders`, `App.devices`, `App.device`, `App.messages`); TSX reads them and calls methods.
- Decoder panel: `Decoders.list()` gives channels and typed options; `DecoderState` and
  `DecoderLoadResult` carry `missingChannels` and errors for an inline state.
- Messages from `IMessageSink` are a log signal (`App.messages`) for toasts or banners; no call
  opens a modal.
- Save and export take a path and a format id (`App.exportFormats`); the file dialog and default
  names belong to the UI.
- Measurements are numbers with a kind (`Session.measurements`); cursors and the viewport are
  `ViewState` with methods (`zoom`, `showRegion`, `setScaleOffset`, cursor calls).

## Waveform (P4)

The waveform is the `pxstudio/waveform` GPU renderer (`ext/pxstudio-wave`) inside
`src/waveform/Waveform.tsx`. Rust owns the viewport: TSX sends intents to `Session` methods,
the core's `ViewState` changes, and the renderer reads the exact view (u64 sample offsets) from
a Rust mirror each frame. Colours come from the `palette` prop, which TSX builds with `token()`
from `wave-bg`, `wave-grid`, `wave-fg`, `cursor`, `trigger`, `selection` and `decode-1..8`;
channel colours come from trace data.

### Motion inventory

| Change | Tool | Tokens |
|---|---|---|
| Zoom In / Zoom Out / Fit buttons, menu "Zoom to Fit" | Rust `AnimatedValue` `viewMix` timed in Rust; the renderer interpolates zoom geometrically, the centre linearly | 240 ms, ease-in-out |
| Wheel zoom and pan | None: each coalesced wheel burst is applied at once, so the view follows the wheel | — |
| Drag pan, cursor drag | None: follows the pointer, no inertia on release | — |
| Hover line | None: follows the pointer | — |
| Live capture data | None: new data is drawn as it arrives, never animated | — |
| Reduced motion | Animated zooms jump to their end | — |

### Bridge calls for the waveform

- `Session.wheel({x, dx, dy, lines, fine, pan})`: returns at once. Bursts coalesce into one core
  job. Three lines or 100 points is one ×1.5 step. `fine` (Ctrl/⌘) is a quarter step. `pan`
  (Shift), or a mostly sideways swipe, pans 40 points per line.
- `Session.dragStart(x)` → `{cursor}`. A cursor within 5 points is picked up; otherwise the drag
  pans. `dragMove(dx)` and `dragEnd()` follow it.
- `Session.hitTest(x)` → `{sample, cursor}`, for context menus.
- `Session.zoomFit(animate?)`, `Session.zoomAnimated(steps, anchor?)`, `Session.viewMix()` (the
  `AnimatedValue` the renderer gets as `viewMix`), `Session.renderHandle` (the `session` prop).
- The renderer queries samples on its own thread. It takes the core's render lock shared, with
  try-lock; while the core thread dispatches an event, the query reports busy, and the renderer
  keeps the last frame and draws again on the next frame.
