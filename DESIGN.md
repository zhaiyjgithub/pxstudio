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
