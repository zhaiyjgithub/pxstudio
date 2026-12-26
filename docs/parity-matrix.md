# PXTOOL → PXStudio feature parity matrix

> Built at 5a9aa64. Rows completed later carry an **Update:** note at the end of the row; the status column keeps the original assessment.

Read-only investigation. Repo state: PXStudio `nsh-build` at 5a9aa64. Nothing was built or run. Two worktrees (`p5-core-gaps`, `p5-app`) sit at the same commit with no committed work, so their items count as **not done**.

## 1. Summary

**Where P5 stands.** The shell, capture toolbar, Device panel, Trigger (logic and DSO), Measure and cursors, Decoders and the protocol list, Search, and file open/save/export are built and tested. They cover the *logic analyzer* workflow of PXTOOL end to end on the demo device.

**What is missing, in order of size.**

1. **Oscilloscope (DSO) and data acquisition (DAQ) modes are mostly absent.** The bridge has the DSO *trigger* only. There is no per-channel vertical control (V/div, offset, coupling, probe factor, trigger level), no timebase, no auto measurements, no calibration, no FFT, Math or Lissajous. In DSO mode the zoom buttons and wheel do nothing (see §4, B1). This is the largest single block and needs bridge work first, and some core work.
2. **Waveform interaction beyond pan, zoom and cursors.** There are no trace headers (colour, rename, row height, reorder, V/div menu), no scroll bars, no bare-key shortcuts, no "jump to zero", no previous/next cursor, no delete-active-cursor key, no hover measurement. Mostly UI-only; the renderer needs a hit-test for lane headers.
3. **Device options from SR_CONF** (threshold voltage, filters, RLE, external clock, channel mode, operation mode, stream buffer, PWM, trigger out). `p5-core-gaps` is working on it. The core service has no generic option list yet, only typed getters.
4. **Glitch filter and signal invert, disk cache, session config files (`.dsc`), import of other formats, export options (range, channels, original/compressed), protocol-list export, decode range, annotation format, stacked decoders, screenshot, multi-session tabs.** All need bridge work; stacked decoders and the `.dsc` format also need core work.
5. **App features:** settings, log panel, MCP, about, i18n, update link, keyboard-shortcut editor, command-line open. `p5-app` covers settings, log, MCP and about. i18n has no work started: PXStudio has no string table at all; PXTOOL has about 340 UI strings in 3 languages plus decoder strings.

**Counts** (rows in §3, each row one user-visible function; "in progress" rows are counted as not done):

| Status | Rows |
| --- | --- |
| done | 20 |
| redesigned | 24 |
| partial | 24 |
| needs core (bridge or core work first) | 45 |
| not done (UI-only or no API) | 32 |
| not applicable (dropped on purpose) | 1 |
| cross-reference (row 116, trigger) | 1 |

Total 147 rows. Many "done" rows in the logic workflow are listed once here and in more detail in DESIGN.md's parity tables (about 90 further rows for trigger, files, search and decoders).

**Behaviour differences found in rows that DESIGN.md calls "done"** (§4): sample depth is a sample-count preset list instead of PXTOOL's duration list, with no 1024 alignment and no RLE; Repeat mode interval differs; export and save file names use `LA/DSO/DAQ` where PXTOOL writes `la/osc/daq`; `F3` means Find Next in PXStudio and "previous cursor" in PXTOOL; default shortcuts differ for start/stop and zoom; the DSO zoom is a no-op; PXStudio's decoder-stacking claim is correct but PXTOOL's dependent-decoder removal claim in the manual is outdated.

**Suggested order** (details in §6): (1) finish the two running workflows; (2) trace headers and bare-key shortcuts (UI-only, unblock everything on the waveform); (3) bridge batch A: timebase, per-channel DSO/analog config, DSO measurements; then DSO UI; (4) bridge batch B: glitch filter and invert, export options and protocol-list export, repeat interval, decode range and format; (5) FFT, Math, Lissajous (bridge plus renderer); (6) calibration; (7) multi-session and `.dsc`; (8) i18n last, but plan the string extraction now.

## 2. Method and legend

- PXTOOL source: the pxstudio import deleted `pv/view`, `pv/dock`, `pv/dialogs`, `pv/toolbars` from the working tree. They exist in `DSView` git history; I read them from `git archive main PXTOOL/pv lang` extracted to `/tmp/pxtool-ref` (outside both repos). Paths below are `PXTOOL/pv/...` in that tree. The user manual `DSView/PXTOOL_User_Manual_en.md` served as the function list and was checked against code.
- PXStudio sources: `src/`, `ext/pxstudio-core` (`src/*.rs`, `cpp/bridge.cpp`), `.nsh/types/pxstudio-core.d.ts`, `core/pxcore/pv/api/*` (the C++ service the bridge calls), `DESIGN.md`.
- Status: **done** = same function and behaviour. **redesigned** = same function, deliberately different UI (recorded in DESIGN.md). **partial** = some of the function. **needs core** = cannot be built in TSX; the *Gap* column says whether the C++ service already has it (**bridge**: add ffi, Rust, d.ts) or the C++ must change (**core**). **not done** = no work, no API blocker (UI-only unless the note says otherwise). **n/a** = removed on purpose.
- *Gap* column: UI = TSX only. bridge = `ext/pxstudio-core` change, C++ service already offers it. core = `core/` change. UI+renderer = needs `ext/pxstudio-wave`.
- DESIGN.md parity tables (files, trigger, search, decoders) were rechecked against the code; rows are reused and marked "DESIGN" where I only confirmed them.

## 3. Matrix

### 3.1 Device and sampling

| # | PXTOOL function (source) | Status | PXStudio | Gap | Note |
| --- | --- | --- | --- | --- | --- |
| 1 | List devices, pick one (`samplingbar.cpp`, device combo) | redesigned | title bar `DeviceTab` (`src/shell/TitleBar.tsx`), `App.devices/openDevice` | – | A menu in the title bar. Hot-plug list updates come from the core. |
| 2 | Device types shown: hardware, Demo, File (`IDS_TOOLBAR_DEVICE_TYPE_*`) | partial | `DeviceTab` lists names only | UI | No Demo/File tag in the list. |
| 3 | Switch work mode: Logic / Data Acquisition / Oscilloscope (`devmode.cpp`) | done | `CaptureControls.tsx` mode `Select` (only when the device has >1 mode) | – | `Session.setWorkMode`. |
| 4 | Sample rate selector (`samplingbar.cpp` `update_sample_rate_selector`) | done | `CaptureControls.tsx` rate `Select` from `sampleConfig().sampleRates` | – | Values from the device. |
| 5 | Buffer / capture depth selector (1-2-5 duration list from HW depth and rate) | partial | `CaptureControls.tsx` depth `Select`, presets in `options.ts:13` | bridge (in progress: `p5-core-gaps`) | Different semantics, see §4 B2. | **Update:** done (P5 core gaps): the device's own depths, aligned to 1024; shown as sample counts, not durations (a recorded redesign). **Update (P6 demo parity):** counts in steps of 1024 with K/M/G (`128K`), each row with its duration at the current rate (`128K · 5.243 ms`); the closed Select shows the depth (redesigned, DESIGN.md "P6 demo parity").
| 6 | DSO horizontal timebase ("Buffer" shows time/div; `hori_knob`) | needs core | none | bridge | `SessionService::set_time_base` exists, not on the bridge; `ViewState::hori_knob` is never assigned (B1). | **Update:** done (P5 DSO): `Session.setTimebase`; the capture toolbar's time per division; zoom steps it.
| 7 | RLE flag derived from the buffer entry (`samplingbar.cpp:1266`) | needs core | none | bridge | Part of the SR_CONF work. | **Update:** done (P5 core gaps): RLE set past the hardware depth.
| 8 | Collect mode Single / Repetitive / Loop | done | `CaptureControls.tsx`, `Session.setCollectMode` | – | Loop is labelled "Rolling" (`options.ts:35`). | **Update (P6 demo parity):** on the demo the collect mode sets the pattern as PXTOOL's `on_mode_changed` (Single `protocol` with its decoders, Repeat/Loop `random`), in the bridge's `set_collect_mode`.
| 9 | Repetitive interval dialog, 0.1 s for demo/stream (`samplingbar.cpp:1526-1536`, `interval.cpp`) | needs core | none | bridge | `SigSession::set_repeat_intvl` exists. B3. | **Update:** done (P5 post-processing): B3.
| 10 | Start / Stop (`samplingbar.cpp` `action_run_stop`) | done | `commands.ts` `capture.toggle`, toolbar, `mod+r` | – | "No channels" toast replaces the modal. |
| 11 | Instant (logic) / Single (DSO) button, label follows mode | partial | `commands.ts` `capture.instant` (menu, `mod+shift+r`) | UI | No toolbar button; label does not follow DSO mode. | **Update:** done (P6): Instant button after Start, Single in DSO, hidden in analog, Stop while its capture runs.
| 12 | Capture status text: waiting for trigger, triggered, % captured, samples captured | redesigned | `StatusBar.tsx`, `TriggerPanel` `phaseLabel` | – | DESIGN. |
| 13 | "Data overflow" and USB speed warnings (`check_usb_device_speed`, `mainwindow.cpp:3344`) | partial | core messages become toasts (`Shell.tsx:showMessages`) | UI | Depends on which messages the core posts; not checked per message. |
| 14 | Device lost, reconnect prompt, firmware load errors | partial | messages as toasts | UI | No reconnect dialog; unchecked with hardware. |
| 15 | Device options panel (operation mode, channel mode, threshold, filter, RLE, ext clock, clock negedge, stream buffer, max height, PWM, trigger out, bandwidth limit) (`deviceoptions.cpp`, `prop/binding/deviceoptions.cpp`) | needs core | none; `DevicePanel.tsx` header says it joins "when the core exposes them" | bridge (in progress: `p5-core-gaps`) | `ISessionService` has typed `get/set_config_*`; no generic list of a device's options. | **Update:** done (P5 core gaps): Device panel Options group from SR_CONF_DEVICE_OPTIONS. **Update (P6 demo parity):** the demo's test-only `VTH` and `CLOCK_EDGE` are removed (PXTOOL's demo has neither); number and bool controls are tested on a fixture, the set path on hardware.
| 16 | Demo pattern | done | `DevicePanel.tsx` | – | | **Update (P6):** the demo loads its pattern's decoders (I²C + 24xx EEPROM, UART, SPI, CAN-FD) at PXTOOL's moments; collect-mode → pattern flip done (P6 demo parity). The demo driver matches DSView's again: no `HAVE_ADVANCED_TRIGGER` listing, so the demo has the simple trigger only, as in PXTOOL.
| 17 | Auto zero / zero calibration prompt on mode or device change (`samplingbar.cpp:614-622, 1309-1320`) | needs core | none | bridge | With calibration (§3.7). |
| 18 | Disk cache settings (enable, RAM window, depth, directory) (`diskcachedialog.cpp`, File menu) | needs core | none | bridge | `SigSession::set/disk_cache_settings` exist. Footer status (`mainwindow.cpp:520-563`) also missing. |
| 19 | Save captured data before switching device or closing | partial | only on file open (`files.ts:247,257`) | UI | `Application.on("quitRequest")` is unused. | **Update:** done (P5): asks before a device switch.

### 3.2 Channels and probes

| # | Function | Status | PXStudio | Gap | Note |
| --- | --- | --- | --- | --- | --- |
| 20 | Channel on/off, All / None (`deviceoptionsdock.cpp`) | redesigned | `DevicePanel.tsx` | – | DESIGN. |
| 21 | Rename channel | done | `DevicePanel.tsx` input, `Session.setTrace` | – | Applies on every edit event. |
| 22 | Change channel colour (header menu) | needs core | `TracePatch.color` exists; no UI | UI | Bridge is ready (`setTrace`). Needs a picker. | **Update:** done (P5 waveform): header colour picker.
| 23 | Channel row height: Auto, 1X, 2X, 4X, 8X, reset one, reset all (`header.cpp`) | not done | `layoutLanes` has fixed sizes (`lanes.ts:28`) | UI | `signalHeightMultiple` setting too. | **Update:** done (P5 waveform): header context menu; heights in Storage, not the session file.
| 24 | Drag to reorder channels (`header.cpp`, `load_channel_view_indexs`) | not done | none | needs core | `TraceInfo` has no view index; bridge change. | **Update:** still needs core (no view index on TraceInfo). **Update (P6):** the demo's `view_index` values are stored in the core but lanes are not ordered by them; scope in DESIGN "P6 parity" (trace order). **Decision (P6):** the user chose to keep PXStudio's lane order (channels by index, math, then decoder rows); `view_index` ordering and drag reorder are not planned for now.
| 25 | Trace header strip with names and per-channel state | not done | `lanes.ts` comment: "trace headers (P5)" | UI+renderer | Lane labels come from the layout; no header column yet. | **Update:** done (P5 waveform): TraceHeaders column. **Update (P6):** header trigger toggles (R, 1, F, 0, C) with PXTOOL's click logic, decoder header with channels and D badge, eye toggle in the toolbar collapses the column.
| 26 | Channel mode limit "max count of channels!" | needs core | none | bridge | `VLD_CH_NUM`, `CHANNEL_MODE` configs. Core refusal text would show as a toast. |
| 27 | Analog→Logic conversion with high/low threshold or Schmitt (`header.cpp`) | needs core | none | bridge | `pv/data/analogtologic.*` exists in core. |
| 28 | Disabled channel → decoder shows error (decoder preserved) (`protocoldock.cpp:770`) | done | `DecoderState.missingChannels` | – | The manual says decoders are removed; the code keeps them. PXStudio keeps them too. |

### 3.3 Trigger

All rows confirmed against `src/features/trigger/*`, `bridge.cpp` and PXTOOL `triggerdock.cpp`, `dsotriggerdock.cpp`. See DESIGN.md "Parity with PXTOOL" (trigger) for the 25 detailed rows. Differences and gaps:

| # | Function | Status | PXStudio | Gap | Note |
| --- | --- | --- | --- | --- | --- |
| 29 | Logic simple, advanced (1-16 stages), serial trigger, position 1–90 %, stream limits | redesigned | `src/features/trigger/*`, `setLogicTrigger` | – | Limits match (`triggerdock.cpp:77, 296-302` vs `bridge.cpp:1123,1311,1324`). |
| 30 | Serial trigger data as hex (`triggerdock.cpp:830`) | not done | `PatternField` only | UI | | **Update:** done (P5 polish): hex input.
| 31 | DSO trigger: position 1–99, source, slope, channel, hold-off, margin | redesigned | `DsoTriggerForm.tsx`, `setDsoTrigger` | – | Hold-off limit 10 s in both (`dsotriggerdock.cpp:243-262`). |
| 32 | DSO trigger **level** (voltage; `SR_CONF_TRIGGER_VALUE`, dragged on the waveform) (`dsosignal.cpp`) | needs core | none | bridge | `DsoTrigger` has no level field. | **Update:** done (P5 DSO): `DsoTrigger` level, a NumberInput in mV in the Trigger panel (dragging on the waveform not done).
| 33 | Trigger in session files | needs core | none | bridge (in progress: `p5-core-gaps`) | | **Update:** done (P5 core gaps): trigger saved in the .dsl session entry and restored.
| 34 | Auto-trigger on DSO channel (`auto_trig`, `auto_start`) | needs core | none | bridge | `DsoSignal::auto_start` exists in core. | **Update:** done (P5 DSO): `Session.dsoAutoSet`, "Auto set" in the Trigger panel.
| 35 | Trigger time / trigger-relative time in ruler and cursors | not done | times are `sample/rate` from sample 0 (`measure/format.ts:25`) | bridge | PXTOOL labels a `T` marker (`ruler.cpp:558`) and shifts DSO cursor times by the trigger (`cursor.cpp has_hoff`). | **Update:** done (P5 final): View > Time from Trigger; ruler, cursor times, readout.
| 36 | Trigger mark on waveform | done | renderer, `ViewState.triggerSample` | – | |

### 3.4 Waveform view and navigation

| # | Function | Status | PXStudio | Gap | Note |
| --- | --- | --- | --- | --- | --- |
| 37 | Wheel zoom around pointer (×1.5 per step) | done | `viewport.rs:wheel_intent` | – | Small-delta behaviour differs (B8). |
| 38 | Pan by drag | done | `Waveform.tsx`, `dragStart/Move/End` | – | |
| 39 | Pan by sideways wheel, Shift+wheel | done | `viewport.rs` | – | |
| 40 | Zoom in / out / fit buttons and menu | done | `commands.ts` `view.*`, toolbar | – | Animated 240 ms. Broken in DSO mode (B1). |
| 41 | Page up/down pans one view width (`mainwindow.cpp:3021`) | not done | none | UI | `Session.setScaleOffset` is enough. | **Update:** done (P5 waveform): Page Up/Down.
| 42 | Jump to zero (`F7`, `sc_jump_zero`) | not done | none | UI | | **Update:** done (P5 waveform): F7.
| 43 | Horizontal and vertical scroll bars (`waveformscrollbar`, `verticalscrollbar`) | not done | none | UI | The dock has no scroll bar; long captures rely on drag and zoom. | **Update:** done (P5 waveform): WaveScrollBar horizontal and vertical.
| 44 | Ruler with time ticks | done | renderer `ruler.rs` | – | Format differs from PXTOOL's `+1.250us` (B7). |
| 45 | Quick scroll, auto scroll latest data, "Used abort data" options (`applicationpardlg.cpp`) | needs core | none | bridge | Settings workflow (p5-app) only covers UI prefs unless the core gets the flags. | **Update:** done (P5 final): follow newest data, keep aborted data; quick scroll dropped (no inertia by design).
| 46 | Context menu: Add X-cursor, Add Y-cursor (`viewport.cpp`) | partial | `WaveformPanel.tsx` has Add Cursor Here, Remove, Clear Measure Point, Zoom to Fit | UI | X cursors only (§3.5). | **Update:** done (P5 final): Add X Cursor / Add Y Cursor.
| 47 | Zoom to selected region (region options) (`regionoptions.cpp`) | partial | `Session.showRegion` | UI | The cursor-pair region dialog is not built; `showRegion` is used by search and protocol rows. | **Update:** done (P5 polish): View > Zoom to Selection between cursors.
| 48 | Search cursor line and hit marker (`view.cpp:580-610`) | not done | none | UI+renderer | DESIGN open point. | **Update:** done (P5 polish): hit marker in the waveform.
| 49 | Bare-key shortcuts S, I, T, D, M, R, O, Left/Right zoom, 0/1 + Up/Down V/div (`mainwindow.cpp:2993-3100`) | not done | none | UI | One command list already drives menu and toolbar. | **Update:** done (P5 waveform): bare keys via keymap, not while editing.
| 50 | FFT view (second viewport with its own zoom) | needs core | none | core | See §3.8. | **Update:** done (P5 math): spectrum view with its own frequency axis and zoom.

### 3.5 Cursors and measurements

| # | Function | Status | PXStudio | Gap | Note |
| --- | --- | --- | --- | --- | --- |
| 51 | Add cursor at view centre | done | `MeasurePanel.tsx:30-34` | – | Same centre rule as `sc_vernier_create`. No shortcut (PXTOOL `Ctrl+H`). | **Update:** done (P5 waveform): Ctrl+H on macOS, Mod+H elsewhere.
| 52 | Add cursor at pointer (context menu) | done | `WaveformPanel.tsx` | – | |
| 53 | Drag cursor | done | `dragStart` picks within 5 pt | – | |
| 54 | Delete cursor (button, `Delete` key) | partial | row button, context menu | UI | No `Delete` key. | **Update:** done (P5 waveform): Delete removes the active cursor.
| 55 | Previous / next cursor (`F3` / `F4`), centre on it | partial | per-cursor jump button | UI | No navigation keys (B5: `F3` is Find Next). | **Update:** done (P5 waveform): F3/F4.
| 56 | Cursor distance: time and samples | partial | Δ and 1/Δ in `CursorDelta` (`format.ts:66`), samples exist in the data but are not shown | UI | | **Update:** done (P5 polish): samples beside the time.
| 57 | Mouse (hover) pulse measurement: width, period, frequency, duty | redesigned | measure point from a cursor + channel `Select` | UI | A "Measure Pulse Here" context item is open (needs `y` in `WaveContextMenu`). |
| 58 | Floating measurement tooltip toggle | not done | none | UI+renderer | | **Update:** still needs core: hitTest has no lane value. **Update:** the logic hover measure is done (arrows and a pulse card, `Session.pulseAt`, DESIGN.md "Waveform drawing parity"); the toggle (Measure panel switch) and the DSO/analog hover value are done too.
| 59 | Edges: rising, falling, total between cursors on a channel (`measuredock.cpp:118-163, 401-560`) | needs core | none | bridge | Counting needs a core query; `LogicSnapshot` has the data. | **Update:** done (P5 final): edge counts between cursors.
| 60 | Y cursors (voltage), X/Y pairs (`xcursor.cpp`) | needs core | none | core | DSO/analog only; model has `XCursor`, not on the bridge. | **Update:** done (P5 final): Y cursors and X/Y pairs.
| 61 | Measurements in the status bar | redesigned | `MeasureReadout.tsx` | – | |
| 62 | Cursor times typed in | not done | read-only list | UI | `Session.moveCursor` ready. | **Update:** done (P5 UI gaps): typed in the Measure panel.

### 3.6 Decoders and protocol list

| # | Function | Status | PXStudio | Gap | Note |
| --- | --- | --- | --- | --- | --- |
| 63 | Add decoder from searchable list | redesigned | `DecodersPanel.tsx` | – | Both/C/Py filter dropped (no Python). |
| 64 | Channel binding, options per kind, required-channel state | redesigned | `DecoderEditor.tsx`, `Session.addDecoder/updateDecoder` | – | |
| 65 | Edit settings, re-decode in place | redesigned | `updateDecoder` | – | |
| 66 | Remove one decoder | redesigned | card button, no confirm | – | |
| 67 | Remove all decoders (confirm) | not done | none | UI | `ISessionService::clear_all_decoders` exists; looping `removeDecoder` is enough. | **Update:** done (P5 polish): with a confirmation.
| 68 | Stacked decoders | needs core | none | core | `SessionService::add_decoder` returns `ConfigNotSupported` for stacking (`session_service.cpp:2113`, body under `#if 0`). | **Update:** done (P5 decoders): stacked decoders.
| 69 | Decode range from two cursors (`decoderoptionsdlg.cpp`) | needs core | none | bridge | | **Update:** done (P5 decoders): decode range from two cursors.
| 70 | Translate parameter names checkbox | needs core | none | bridge | Display option; low value. | **Update:** still not done: decoder option names come from the C decoders.
| 71 | Annotation data format hex/dec/bin/ascii (`decoderstatus`) | needs core | none | bridge | `m_format` set to hex at `session_service.cpp:2405`. | **Update:** done (P5 decoders): hex/dec/bin/ascii where the decoder gives a value slot.
| 72 | Protocol list: table of annotations, jump on select | redesigned | `ProtocolPanel.tsx` | – | |
| 73 | Show / hide rows | redesigned | row filter | – | One row or all rows. |
| 74 | Time-ordered list across rows | partial | rows one by one | needs core | DESIGN open point. | **Update:** done (P5 decoders): time order across rows.
| 75 | Annotation keyword search with count and prev/next (`searchcombobox.cpp`, `keywordlineedit.cpp`) | not done | none | needs core | Needs a core query over annotation text. | **Update:** done (P5 decoders): keyword search with count and previous/next.
| 76 | Protocol list viewer dialog (map zoom: fixed, fit) (`protocollist.cpp`) | not done | none | UI | The dock panel covers the common use. |
| 77 | Export protocol list as CSV/TXT (`protocolexp.cpp`) | needs core | none | bridge | `export_decoder_table`, `export_data_table_csv` exist. | **Update:** done (P5 post-processing): Protocol panel export.
| 78 | Decoder trace states: error, "Zoom in for details", "Unshown" | partial | lanes show rows; card shows state | UI+renderer | | **Update:** "Zoom in for details" and "Unshown" are drawn in the lanes with PXTOOL's rules, plus hexagon annotations, data-bit marks and lane tint (DESIGN.md "Waveform drawing parity"); the error text stays on the card.
| 79 | Python/C engine switch | n/a | – | – | No Python. |

### 3.7 Search

| # | Function | Status | PXStudio | Gap | Note |
| --- | --- | --- | --- | --- | --- |
| 80 | Per-channel pattern `0 1 X R F C` | redesigned | `SearchPanel.tsx` | – | |
| 81 | Previous / Next | redesigned | `Session.search`, F3 / Shift+F3 | – | See B5 for the F3 clash. |
| 82 | Search All, ≤10000, count, table of #, time, sample | done | `searchAll` | – | Limit matches (`searchdock.cpp:346` vs DESIGN). |
| 83 | Jump to result, zoom ~5 samples/px | done | `jump.ts` | – | |
| 84 | Search cursor marker in the waveform | not done | none | UI+renderer | | **Update:** done (P5 polish): hit marker. **Update:** the matrix had missed PXTOOL's edge arrows on the hovered logic trace (`edge_nav_button.cpp`, `viewport.cpp navigate_to_edge`); now done: previous/next edge arrows that move this marker (DESIGN "Edge arrows in the waveform").
| 85 | Pattern kept per session | redesigned | `state.ts` | – | |
| 86 | Search keywords in Log panel (prev/next/exact) | not done | none | UI | With the log panel (p5-app). | **Update:** done (P5 polish): exact toggle, previous/next.

### 3.8 Glitch filter and invert

| # | Function | Status | PXStudio | Gap | Note |
| --- | --- | --- | --- | --- | --- |
| 87 | Per-channel Invert | needs core | none | bridge | `ISessionService::set_signal_invert` exists. | **Update:** done (P5 post-processing): Filter panel.
| 88 | Per-channel glitch removal: threshold (samples), mode Both/High/Low, Apply, Clear, status ("n regions", "No glitches found") (`glitchfilterdock.cpp`) | needs core | none; no sidebar panel | bridge | `set_glitch_filter`, `clear_glitch_filter` exist. Unavailable while capturing and for Loop captures. | **Update:** done (P5 post-processing): Filter panel.

### 3.9 Files and import / export

DESIGN.md has the full table (24 rows). I confirmed the status of each against `src/features/files/*` and `bridge.cpp`. Compact view:

| # | Function | Status | PXStudio | Gap | Note |
| --- | --- | --- | --- | --- | --- |
| 89 | Open `.dsl` | redesigned | `OpenDialog.tsx`, `App.openFile` | – | Path field and recent list. Native browse: in progress (`p5-core-gaps`). |
| 90 | Open via system (double-click, Open With) | partial | `files.ts:444` `Application.on("openFiles")` | UI | `nsh.json` has no `fileTypes`, so the OS offers no association. No command-line argument read at first launch. |
| 91 | Drag a file onto the window | not done | none | UI | No window drop event in the NSH types per DESIGN. |
| 92 | Save session `.dsl` with progress | redesigned | `TransferDialog`, `TaskCard`, `Session.save` | – | |
| 93 | Save As | redesigned | same command as Save | – | |
| 94 | Export other formats, format select, last format and folder | redesigned | `TransferDialog`, `Session.export` | – | Default name differs (B4). |
| 95 | Export range (cursor A to B), channel subset, original/compressed, analog down-sample, ISO-8601 timestamps | needs core | `ExportOptions` = path and format | bridge | `api::ExportConfig` has `channels`, `start_sample`, `end_sample`, `analog_downsample_ratio`, `iso8601_timestamp`, `include_headers` (`types.h:370`). | **Update:** done (P5 post-processing): range, channels, original/compressed, format options in the Export dialog.
| 96 | Per-format options (`inputoutputoptionsdlg`, `sr_output_options_get`) | needs core | none | bridge | | **Update:** done (P5 final): format options in the Export dialog.
| 97 | Cancel a running save/export | needs core | none | bridge | | **Update:** done (P5 post-processing): Cancel on the progress card.
| 98 | Import other formats (CSV and other `sr_input` modules) | done | `App.importFormats`, `App.importPlan`, `App.importFile`; File > Import submenu | – | **Update:** File > Import with Import Other Formats… and the 13 libsigrok input formats; options step, DSView CSV detection, new session tab, translated failure reasons. |
| 99 | Session config `.dsc` Load / Store / Default (`mainwindow.cpp:2078-2707`, `gen_config_json`) | needs core | none | core | `AppConfig` and `SigSession` hold the settings; PXTOOL writes device, trigger, channel order and decoders into one JSON. | **Update:** done (P5 sessions): File > Session Configuration.
| 100 | Screenshot to PNG/JPEG (`on_screenShot`) | not done | none | UI | No window capture in NSH 0.10 per DESIGN. |
| 101 | Save captured data? on open / quit / device switch | partial | open only | UI | | **Update:** done (P5): asks on open, quit and device switch.
| 102 | Mixed-signal (MSO) save | needs core | none | core | |
| 103 | Open a file in a new tab | not done | single session | bridge | See §3.14. | **Update:** done (P5 sessions): a file opens in its own tab.

### 3.10 Oscilloscope (DSO)

| # | Function | Status | PXStudio | Gap | Note |
| --- | --- | --- | --- | --- | --- |
| 104 | DSO channel rendering | partial | `analog_columns` in renderer; `layoutLanes` gives `dso` lanes 96 pt | – | Demo only; no scale, no zero line labels, no V/div. |
| 105 | Per-channel enable | done | Device panel | – | |
| 106 | V/div (knob, keys 0/1 + Up/Down, `Set V/div...` menu), Auto range | needs core | none | bridge | `SessionService::set_probe_config` (`ProbeConfig.vdiv`) exists. | **Update:** done (P5 DSO): V/div Select per channel in the Scope panel (Auto range: Auto set).
| 107 | Vertical offset / position | needs core | none | bridge | `DsoSignal::set_zero_ratio`. | **Update:** done (P5 DSO): offset NumberInput per channel (device counts).
| 108 | Coupling AC / DC / GND (`SR_CONF_PROBE_COUPLING`) | needs core | none | bridge | `ProbeConfig.coupling`. | **Update:** done (P5 DSO): Coupling per channel in the Scope panel.
| 109 | Probe factor 1x/10x… | needs core | none | bridge | `ProbeConfig.vfactor`. | **Update:** done (P5 DSO): Probe factor per channel in the Scope panel.
| 110 | Bandwidth limit | needs core | none | bridge | SR_CONF. |
| 111 | Horizontal timebase and zoom as timebase knob | needs core | none | bridge | B1. | **Update:** done (P5 DSO): B1 fixed.
| 112 | Run / Stop, Single | partial | Start / Stop; no DSO Single button | UI | |
| 113 | Auto measurements: Freq, Period, ±Duty, +Count, Rise/Fall, ±Width, BrstW, Ampl, High/Low, RMS, Mean, PK-PK, Max/Min, ±Over (`dsomeasure.cpp`, `dsosignal.cpp:get_measure`, `DSO_MEASURE_TYPE`) | needs core | none | bridge | `get_measurements()` is logic-pulse only (`session_service.cpp:2807`). | **Update:** done (P5 DSO): `Session.dsoMeasurements`, 20 kinds in the Scope panel table.
| 114 | Measure item picker per channel, shown in the status area (`viewstatus.cpp`) | needs core | none | UI after 113 | | **Update:** partial (P5 DSO): all kinds shown per channel in the Scope panel; no per-channel picker in the status area yet. **Update:** partial (P5 polish): picker component; placement pending the sessions merge. **Update:** done (P5): picker in the status bar in DSO mode.
| 115 | Calibration: auto, manual (gain, offset, compensation), save (`calibration.cpp`, `SR_CONF_CALI`, `ZERO_*`, `PROBE_VGAIN`, `PROBE_PREOFF`, `PROBE_COMB_COMP`) | needs core | none | bridge | No calibration calls in `ISessionService`; they are `SR_CONF_*` through the device agent. |
| 116 | Trigger | see §3.3 | | | |
| 117 | X/Y cursors with voltage and frequency | needs core | none | core | §3.5. | **Update:** done (P5 final): X/Y pair read-out with voltage and frequency.
| 118 | "Trig pos in middle" display option | needs core | none | bridge | | **Update:** done (P5 final): Trigger in the middle.

### 3.11 FFT, math, Lissajous

| # | Function | Status | PXStudio | Gap | Note |
| --- | --- | --- | --- | --- | --- |
| 119 | FFT: enable, length, sample interval, source, window (Rectangle, Hann, Hamming, Blackman, Flat_top), DC ignored, Y mode, dBV range (`fftoptions.cpp`, `spectrumtrace.cpp`) | needs core | none | core + renderer | Service has `enable_spectrum(channel, enable)` only; the options are on `SpectrumTrace`. Needs a second viewport with its own zoom (`viewport.cpp` `FFT_VIEW`). | **Update:** done (P5 math): FFT options in the Function panel.
| 120 | Math channel: add, subtract, multiply, divide with two sources (`mathoptions.cpp`) | needs core | none | bridge + renderer | `enable_math(ch1, ch2, type)` exists. | **Update:** done (P5 math): math lane, four operations, two sources.
| 121 | Lissajous: X and Y channel, percent (`lissajousoptions.cpp`) | needs core | none | bridge + renderer | `enable_lissajous` exists; needs an XY lane kind in the renderer. | **Update:** done (P5 math): XY view.

### 3.12 Analog / data acquisition mode

| # | Function | Status | PXStudio | Gap | Note |
| --- | --- | --- | --- | --- | --- |
| 122 | Capture and render analog channels | partial | `TraceKind` `analog`, `analog_lane` in `scene.rs` | – | Not exercised beyond the demo. |
| 123 | Channel coupling, offset, range, bandwidth limit | needs core | none | bridge | |
| 124 | Value axis, "Out of range" label | not done | none | UI+renderer | | **Update:** done (P5 polish): value axis and Out of range.
| 125 | Cursor measurement X and Y | partial | X only | core | | **Update:** done (P5 final): X and Y read-outs in analog mode.
| 126 | Hide trigger, decode, search in this mode | partial | Trigger panel explains analog has none; Decoders and Search panels stay in the activity bar | UI | PXTOOL hides the buttons (`trigbar.cpp reload`). |

### 3.13 Settings, shortcuts, log, MCP, about, i18n, updates

| # | Function | Status | PXStudio | Gap | Note |
| --- | --- | --- | --- | --- | --- |
| 127 | Themes (6) | redesigned | System, Light, Dark in View menu | – | DESIGN. |
| 128 | Font size | redesigned | NSH type scale | – | |
| 129 | Display options dialog (quick scroll, auto scroll, used abort data, trig pos in middle, profile in bar) | needs core | none (in progress: `p5-app`) | bridge for the first four | | **Update:** done (P5 final): Settings > General > Display.
| 130 | Window layout and sidebar persisted | done | `src/store/prefs.ts` | – | |
| 131 | Keyboard shortcut editor, conflict warning (`shortcutdlg.cpp`) | not done | fixed `commands.ts` shortcuts | UI | | **Update:** done (P5 settings): Settings > Keyboard, per-command rebinding with the refusal shown inline.
| 132 | Log panel: level, search, exact, prev/next, clear | not done | placeholder (`panels.tsx`: `log`) (in progress: `p5-app`) | bridge | Core log in `pv/log.cpp` is not on the bridge. | **Update:** done (P5 log): Log panel with level filter, search and clear (prev/next not done).
| 133 | Log options: level 0–5, save to file, append, open, clear (`logobar.cpp`) | not done | none (in progress: `p5-app`) | bridge | | **Update:** done (P5 final): Log options popover in the Log panel. **Update:** redesigned (MCP spec phase 1): one JSONL file per start; append removed, Open opens the log folder, saving on by default.
| 134 | MCP service panel: status, restart, copy commands, open web console (`mcpcontroldock.cpp`) | not done | none (in progress: `p5-app`) | core | `core/pxcore/pv/api/` has no `mcp_transport` (PXTOOL has it). | **Update:** partial (P5 MCP): MCP panel UI; the server needs core. **Update:** done (MCP spec phases 2–3): server in pxstudio-core (127.0.0.1:10110, the 17 PXTOOL tools), panel with Start/Stop/Restart and recent calls; web console out of scope (user decision). **Update:** extended (MCP spec phases 4–8): 96 tools (device, trigger, sessions, data, measure, decode, analysis and jobs, logs) and 3 prompts beyond the 17 PXTOOL tools; see DESIGN.md MCP and `scripts/mcp-smoke.sh`.
| 135 | About dialog with version and changelog | not done | none (in progress: `p5-app`) | UI | | **Update:** partial (P5 about): About with version and the GPL text; no changelog (needs a NEWS file).
| 136 | Manual, bug report, update (open URLs) | not done | none | UI | PXTOOL opens `ug.pdf`, the GitHub issues page and the vendor download page (`logobar.cpp:211-228`); no auto-update. | **Update:** done (P5 polish): Help menu links.
| 137 | Language: English, 简体中文, 繁體中文 | not done | none | UI | PXStudio text is hard-coded English. `nsh` has `t()`, `setLocale`, `addTranslations` (`.nsh/types/nsh/i18n.d.ts`). `scripts/` (i18n conversion in AGENTS.md) does not exist. Source: 342 strings in `lang/en/{dlg,msg,toolbar}.json` plus `lang/cn`, `lang/tw` and decoder tables `lang/*/dec/`. | **Update:** partial (P5 i18n): English and 简体中文 with Settings > Language; 繁體中文 open (needs a native writer); core texts stay English.
| 138 | Decoder option text localisation | partial | `plainDesc` strips the Chinese gloss (`spec.ts`) | core | DESIGN: core should expose a locale. |
| 139 | Command-line: open one file, log level, save log, version, help (Appendix A) | not done | `openFiles` only | UI | NSH `secondInstance` event gives args on Windows and Linux. | **Update:** partial (P5 polish): opens a file named on the command line; single instance on Windows/Linux; no log-level flags.

### 3.14 Multi-session and tabs

| # | Function | Status | PXStudio | Gap | Note |
| --- | --- | --- | --- | --- | --- |
| 140 | Session tab bar with "+" and per-tab close, one session per device or file (`mainwindow.cpp:940-1070, 1338-1420`) | redesigned | one device tab menu | bridge | `IAppService::create_session/set_active_session` exist (`iapp_service.h:23-30`); the bridge exposes one session (`App.session()`). | **Update:** done (P5 sessions): document tabs in the title bar.
| 141 | Previous / next tab (`F5` / `F6`), close session (`Ctrl+W`) | not done | none | bridge | | **Update:** still needs core (one session; F5/F6 reserved, disabled). **Update:** done (P5 sessions): F5/F6, Mod+W.
| 142 | Open file in its own tab | not done | replaces the device | bridge | | **Update:** done (P5 sessions): Open always adds a tab.

### 3.15 Menus and toolbar groups

| # | Function | Status | PXStudio | Gap | Note |
| --- | --- | --- | --- | --- | --- |
| 143 | File menu: Open, Save, Export, Config, Disk cache, Capture, Exit | partial | File menu has Open, Open Recent, Save, Export, Quit (non-macOS) | – | Missing items are the rows above. |
| 144 | Window menu: Themes, Language, Display options, Shortcuts | partial | View > Appearance only | – | | **Update:** partial (P5): Settings has Appearance, Language and Keyboard; View > Appearance stays.
| 145 | Help menu: Manual, Bug report, Update, Log options, About | not done | none | UI | | **Update:** done (P5 polish): Help menu.
| 146 | Function toolbar by mode: Trigger, Decode, Measure, Search, Function (FFT, Math, Lissajous), Display | redesigned | activity bar (5 panels), not mode-aware | UI | |
| 147 | Sidebar panels: Trigger, Decode, Measure, Search, Options, Filter, Log, MCP | partial | Device, Trigger, Measure, Decoders, Search | UI | Filter, Log, MCP missing. |

## 4. Behaviour differences found where PXStudio claims "done"

Each item cites both repos. Line numbers are in the trees named in §2.

**B1. In DSO mode zoom is a no-op.** PXTOOL maps zoom steps to the horizontal timebase in DSO mode (`PXTOOL/pv/view/view.cpp:303-349`; `samplingbar.cpp:1138-1175 hori_knob`). The ported `ViewState::zoom` (`core/pxcore/pv/model/viewstate.cpp:110-143`) calls `hori_knob` if set, and returns without changing the scale otherwise. No code assigns it (`grep hori_knob` finds only `viewstate.h:98` and `viewstate.cpp`). So zoom in/out, wheel zoom and "fit" cannot change a DSO view's scale on PXStudio today. Needs `set_time_base` on the bridge and a `hori_knob` that steps the timebase list.

**B2. Sample depth semantics.** PXTOOL's "Buffer" list is a *duration* in a 1-2-5 sequence derived from the hardware depth and the current rate (`samplingbar.cpp:960-1008`), and the limit committed is `ceil(duration × rate)` rounded up to a multiple of 1024 (`samplingbar.cpp:1252-1255`, `SAMPLES_ALIGN = 1023`, `core/libsigrok/libsigrok.h:111`), with `SR_CONF_RLE` set when the entry is an RLE one (`samplingbar.cpp:1266`). PXStudio offers fixed sample counts 10 K, 100 K, 1 M, 10 M plus the current value (`options.ts:13-16`) and writes the number straight through (`bridge.cpp:713` → `session_service.cpp:978`). Consequences: values beyond the device's hardware depth are accepted from the UI list, the limit is not aligned, and RLE depths cannot be chosen. In progress in `p5-core-gaps` ("device sample depths"); the plan should also carry alignment and RLE and show durations, since the rate and depth interact.

**B3. Repeat interval.** PXTOOL fixes 0.1 s for the demo device and stream mode and asks for the interval otherwise (`samplingbar.cpp:1526-1536`). PXStudio leaves the session default of 1 s (`core/pxcore/pv/sigsession.cpp:90`) and only changes it for hardware in stream mode (`sigsession.cpp:663-668`). On the demo device, Repeat runs at one capture per second instead of ten.

**B4. File names.** PXTOOL names saves and exports `<device>-<acronym>-yyMMdd-hhmmss` using libsigrok's lower-case acronyms `la`, `osc`, `daq` (`PXTOOL/pv/storesession.cpp:2023-2060, 2085-2100`; `core/libsigrok/libsigrok-internal.h:339-342`) and the time of the capture (`get_session_time`). PXStudio writes `LA`, `DSO`, `DAQ` (`src/features/files/names.ts:57`) from the clock at dialog time (`defaultName`, `names.ts:60`). DESIGN.md says "uses the work mode's short name"; it differs in case, in the oscilloscope acronym and in the time source. Decision needed: keep PXTOOL's names so existing user files sort the same.

**B5. Shortcut table differs, and `F3` has two meanings.** PXTOOL defaults (`config/appconfig.h:149-168`): F1 start, F2 stop, F3/F4 previous/next cursor, F5/F6 previous/next tab, F7 jump to zero, F8/F9/F10 zoom in/out/fit, Ctrl+H add cursor, Ctrl+G measure, Ctrl+1/2/3 options/decode/measurement, Ctrl+F search, Ctrl+W close session, Delete removes the active cursor (`mainwindow.cpp:2814`). Save, Save As and Export are Ctrl+S / Ctrl+Shift+S / Ctrl+E. PXStudio (`src/shell/commands.ts`): `mod+r` start/stop, `mod+shift+r` instant, `mod+plus`/`mod+minus`/`mod+0` zoom, `f3`/`shift+f3` Find Next/Previous, `mod+alt+1…5` panels, `mod+b`, `mod+j`. A PXTOOL user pressing F3 expects "previous cursor"; here it moves the search. Either keep the PXTOOL meaning for F-keys or document the change in DESIGN.md. Also missing: the bare keys S, I, T, D, M, R, O, Left/Right, PageUp/PageDown and `0`/`1` plus Up/Down (`mainwindow.cpp:2993-3100`).

**B6. Collect-mode names.** PXTOOL: Single, Repetitive, Loop (`lang/en/toolbar.json`). PXStudio: Single, Repeat, Rolling (`options.ts:33-36`) for the same `COLLECT_LOOP`. Manual section 3.6 calls it Loop ("for long observation; some post-processing unavailable"). "Rolling" is not what the mode does in the core for logic capture; pick one name.

**B7. Time text.** PXTOOL prints signed fixed-decimal times (`+1.250us`) with the ruler's current prefix (`view/ruler.cpp:145-168`); PXStudio prints four significant digits with a space and `µs` (`src/features/measure/format.ts:8-22`). Deliberate redesign; recorded here because exported or copied numbers differ.

**B8. Trackpad zoom.** PXTOOL: any wheel delta with magnitude ≤ 80 zooms by a full 1.5 steps; larger deltas by `delta/80` (`view/viewport.cpp:1437-1441`). PXStudio zooms 1 step per three lines or 100 points, proportional to the delta (`ext/pxstudio-core/src/viewport.rs:23-27, 64-70`). A mouse notch (120) gives one step in both. A trackpad gives many small steps in PXStudio and one 1.5 step per event in PXTOOL. Probably better in PXStudio; not recorded in DESIGN.md.

**B9. Channel enable limits.** PXTOOL checks the channel-mode limit and shows "max count of channels!" (`dock/deviceoptionsdock.cpp`, `SR_CONF_VLD_CH_NUM`). PXStudio's `set_trace_enabled` (`bridge.cpp:796`) → `SessionService::set_channel_enabled` (`session_service.cpp:898`) only calls `enable_probe`; whether libsigrok refuses over-limit channels was not checked. Verify with a hardware device.

**B10. Start without channels.** Both refuse. PXTOOL: modal "All channel disabled! Please enable at least one channel." PXStudio: toast "No channels are on" (`store/core.ts`). Equivalent.

**B11. DESIGN.md corrections.**
- Files table row "Export default name `<device>-<mode>-<time>.<ext>` … done" should say "differs, B4".
- Files table row "Open a file in a new tab: not done / bridge has one session": the C++ `IAppService` already supports sessions; the limit is in the bridge.
- Stacking row: confirmed (`session_service.cpp:2113`).
- Trigger table: "Trigger time … not done" matches code. DSO trigger *level* is not listed in DESIGN.md and is missing (row 32).
- DESIGN.md "Open points" for Measure says pulse measurement is logic only; confirmed (`session_service.cpp:2807-2837`).
- Manual §4.9.4 says decoders on disabled channels are removed; PXTOOL's code keeps them (`protocoldock.cpp:770-805`). PXStudio matches the code.

## 5. Gap classification

**UI-only** (TSX over existing bridge calls): rows 11, 19, 22, 23, 25, 30, 41–43, 46, 47, 49, 54–56, 62, 67, 76, 90, 91, 100, 101, 126, 131, 135, 136, 139, 145–147. This includes the trace header, row height, colour picker, bare keys, previous/next cursor, jump to zero, scroll bars, remove-all decoders, cursor time entry, Instant/Single toolbar button, serial-trigger hex input, Help menu links, shortcut editor, command-line open, `fileTypes` in `nsh.json`.

**Bridge only** (the C++ service already has the function; add ffi, Rust, `.d.ts`, tests): timebase (6), repeat interval (9), probe config: V/div, coupling, factor, offset (106–109), DSO and DAQ measurements read-out of `get_measure` (113, needs a small accessor), glitch filter and invert (87–88), export range/channels/options (95), protocol-list export (77), math and Lissajous enable (120–121), disk cache (18), multi-session (140–142), log accessors (132–133, in progress), display flags (45, 129), analog→logic (27), DSO trigger level and auto (32, 34), decode range and annotation format (69, 71), calibration SR_CONF calls (115, 17).

**Core work** (C++ changes in `core/`): stacked decoders (68), session config file (99), Y cursors (60), FFT options and spectrum viewport (119), MCP transport (134), generic SR_CONF option list (15, in progress), annotation text search (75), MSO save (102), decoder text locale (138), channel reorder index (24), edge counting (59, may be done in the bridge with the snapshot API).

**Renderer** (`ext/pxstudio-wave`): trace headers hit-testing and column (25), FFT lane, XY lane, search marker (48, 84), vertical axis for analog/DSO (124).

## 6. Suggested order for the remaining gaps

1. **Finish the two running workflows** (`p5-core-gaps`, `p5-app`), then merge. They own `nsh.json`, `App.tsx`, `DESIGN.md` and the bridge; start nothing else that touches those until they land. Ask `p5-core-gaps` to carry alignment and RLE with the depth list (B2), and to fix B3 (repeat interval) while it is in the sampling code.
2. **Waveform interaction, UI-only** (no bridge risk, high daily use): trace header column with colour, rename, row height and reorder-as-later; bare-key and F-key shortcuts decided under B5; previous/next cursor, jump to zero, page keys, Delete; scroll bar. Decide the F3 conflict first.
3. **Bridge batch A, oscilloscope foundations:** `setTimeBase` plus a `hori_knob` hook (fixes B1), `ProbeConfig` get/set (V/div, offset, coupling, factor), DSO trigger level, DSO measurement values. Then the DSO UI: Device panel DSO section, trace header V/div menu, measurement picker in the status bar, Single button. This unblocks rows 104–118 and the DAQ rows.
4. **Bridge batch B, logic post-processing and files:** glitch filter and invert panel (own sidebar icon), export options (range from cursors, channels, original/compressed), protocol-list export, decode range and annotation format, edge counting, remove-all decoders. All use C++ service calls that exist.
5. **FFT, Math, Lissajous:** needs renderer lanes (FFT viewport with its own zoom, XY lane). Do after batch A so channel scale and units exist. FFT options need core exposure.
6. **Calibration:** SR_CONF-heavy and device-specific, so it needs hardware. Last of the DSO items; the zero-adjust prompt (17) belongs with it.
7. **Session config `.dsc`, trigger in session files, multi-session tabs:** these touch `App`/`Session` ownership and the file format; do them together once the single-session model is stable. Trigger in session files is already in `p5-core-gaps`.
8. **Disk cache, stacked decoders, MCP transport, Y cursors:** core features with the least UI; schedule by demand.
9. **i18n:** write the extraction script (`scripts/`, referenced by AGENTS.md but missing) after the UI strings settle; use `nsh` `t()` and `addTranslations`. The 342 PXTOOL strings are a starting glossary, not a 1:1 table, since many dialogs are redesigned. Start by routing new strings through one `t()` helper now so the late pass is mechanical.

## 7. Evidence index (files read)

PXTOOL (extracted from `DSView` `main`): `pv/mainwindow.cpp`, `pv/toolbars/{samplingbar,trigbar,titlebar,filebar,logobar}.cpp`, `pv/dock/{triggerdock,dsotriggerdock,deviceoptionsdock,measuredock,searchdock,protocoldock,glitchfilterdock,logdock,mcpcontroldock,sidebar}.cpp`, `pv/dialogs/{applicationpardlg,shortcutdlg,diskcachedialog,interval,protocolexp,protocollist,decoderoptionsdlg,regionoptions,about}.cpp`, `pv/view/{view,viewport,ruler,header,dsosignal}.cpp`, `pv/storesession.cpp`, `pv/config/appconfig.h`, `lang/en/*.json`, `DSView/PXTOOL_User_Manual_en.md`.

PXStudio: `src/shell/{Shell,TitleBar,StatusBar,commands,menu,panels,format}.ts(x)`, `src/features/{capture,trigger,measure,decoder,search,files,waveform}/*`, `src/store/core.ts`, `src/waveform/lanes.ts`, `ext/pxstudio-core/src/{viewport,model}.rs`, `ext/pxstudio-core/cpp/bridge.cpp`, `.nsh/types/pxstudio-core.d.ts`, `core/pxcore/pv/api/{isession_service,iapp_service,types,session_service}.*`, `core/pxcore/pv/model/{viewstate,dsosignal}.*`, `core/pxcore/pv/sigsession.*`, `DESIGN.md`.

Not verified: any behaviour with real hardware; the count of strings that were never user-visible in `lang/`; row-by-row text of the core's messages (rows 13, 14).
