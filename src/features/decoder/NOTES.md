# Decoder feature notes

Working notes of the p6-demo-decoders workflow: what PXTOOL (`../DSView/PXTOOL`) does, what PXStudio does
instead, and what is left. DESIGN.md and docs/parity-matrix.md belong to another workflow while this one runs;
the orchestrator folds these notes into them.

## Demo decoders

PXTOOL's `MainWindow::load_demo_decoder_config(pattern)` (`pv/mainwindow.cpp:3987`) opens
`<AppData>/demo/logic/<pattern>.demo`, hands its `decoders` entry to `StoreSession::load_decoders`
(`pv/storesession.cpp:1738`) and sets the channels' view order from the `session` entry
(`load_channel_view_indexs`). The `protocol` pattern brings `1:I²C` (sda 0, scl 1) with a stacked 24xx EEPROM,
`1:UART` (rx 5), `1:SPI` (clk 12, cs 13, miso 15, mosi 14) and `CAN-FD` (can_rx 9).

PXStudio does the same in the bridge: `load_demo_decoders()` in `ext/pxstudio-core/cpp/bridge.cpp` reads
`<resources>/demo/logic/<pattern>.demo` and goes through `load_decoder_array`, like `open_file`. The Rust and
TS APIs did not change: the decoders appear in `decoders()`.

### When PXTOOL loads them

| # | Message / caller | When it fires | What runs for the demo |
|---|---|---|---|
| a | `DSV_MSG_CURRENT_DEVICE_CHANGED` (`mainwindow.cpp:3694-3705`), from `SigSession::set_device` | startup default device, device selection, a new tab on the demo, detach fallback to the demo (never on a tab switch) | logic mode: `del_all_protocol()`, `auto_set_max_scale()`, load unless `"random"` |
| b | `DSV_MSG_DEVICE_MODE_CHANGED` (`:3746-3757`), from `SigSession::switch_work_mode` | work-mode switch | `del_all_protocol()` in every mode; logic and not random: `update()`, load |
| c | `DSV_MSG_DEMO_OPERATION_MODE_CHNAGED` / `DSV_MSG_END_DEVICE_OPTIONS` (`:3869-3907`) | collect-mode change in the sampling bar (Single → `protocol`, Repeat/Loop → `random`) / Device Options dialog closed | only when the pattern differs from the last one: rebuild the channels, `del_all_protocol()`; unless random: collect mode Single, load, and for END_DEVICE_OPTIONS only `start_capture(false)` |
| d | File > Default (`filebar.cpp:268`) | Default | `del_all_protocol()`, then the demo has no default file: no reload |
| e | File > Load (`load_config_from_json`) | session configuration | the pattern is set without the broadcast: the file's decoders only |
| f | File device (`:3669-3693`) | a `.dsl` opened | the file's `decoders` entry |

### Parity

| PXTOOL function | Status | PXStudio | Note |
|---|---|---|---|
| `load_demo_decoder_config`: `demo/logic/<pattern>.demo` `decoders` → `StoreSession::load_decoders` | done | `load_demo_decoders()` → `load_decoder_array` (`bridge.cpp`) | `<resources>/demo/logic` |
| Device changed (startup, device selection, new demo tab): demo, logic, not random | done | `slot_message` on `DSV_MSG_CURRENT_DEVICE_CHANGED` | core `set_device` clears decoders first |
| Mode changed: decoders go in every mode; back in logic the demo's load | done | `set_work_mode` | |
| Pattern changed (only when different): decoders go; not random: Single, load | done | `set_demo_pattern` (Device panel) | |
| END_DEVICE_OPTIONS auto `start_capture(false)` | not done | – | open point: no dialog close in PXStudio |
| Collect mode flips the demo pattern (Single → protocol, Repeat/Loop → random) | not done | – | capture UI (p6-header-toolbar); `set_demo_pattern` already loads once wired |
| Default on the demo | done (unchanged) | `default_config` removes decoders | |
| Session config Load: the file's decoders only | done | `apply_device_options` uses the internal `switch_demo_pattern` | |
| File open: the file's `decoders` | done (unchanged) | `open_file` | |
| Tab switch: no reload | done (unchanged) | `activate_slot` | |
| Legacy ids `1:i2c`, `1:uart`, `1:spi`, `eeprom24xx`, `can-fd` → C ports | done (core) | `resolve_decoder_id` (`can-fd` → `can_fd_c` new) | |
| Channels, options, stacked decoders with options, label | done (core) | `load_decoders`; DSView `rxtx` → `uart_c` `rx` (new, `legacy_channel_id`) | options the C port lacks (`frame`, `parity_check`, `anno_startstop`, `num_*`) are ignored |
| Decoder `show` and row `show` flags | done (core, new) | saved-id keys matched by row title (`key_with_saved_id`) | rows whose title differs in the C port (`Address/Data` vs `Address/data`) keep their default (shown) |
| `view_index` of decoders and channels, `update_all_trace_postion` | needs core | values stored in the core (and saved); lanes not ordered | see below |

### Trace order from `view_index` (decision: recorded, not built)

Evidence: the core stores the order (`model/trace.h:70-71` `get/set_view_index`; `storesession.cpp` sets a
decoder's on load and saves it; the bridge restores a channel's from a `.dsc` and saves it; `sigsession.cpp`
renumbers channels in `init_signals`). Nothing reads it for display: `TraceRaw` and `DecoderRaw` (`ffi.rs`) carry
no view index, no bridge call reorders traces, and `layoutLanes` (`src/waveform/lanes.ts`) puts enabled traces in
index order, then the math lane, then every decoder's rows.

PXStudio applies the `view_index` values to the core only, as `load_channel_view_indexs` does, so a stored `.dsc`
keeps PXTOOL's order. Building the order needs:

- the bridge: `TraceRaw.view_index`, `DecoderRaw.view_index` and a reorder call;
- the Rust model fields;
- `layoutLanes` merging traces, the math lane and decoder lanes by view index;
- renumbering decoders together with channels (PXTOOL `View::update_all_trace_postion`);
- drag reorder in `src/waveform/TraceHeaders.tsx` (p6-header-toolbar's file).

### Open points

- No automatic `start_capture(false)` after a pattern change (PXTOOL does it only when the Device Options dialog
  closes; PXStudio's pattern Select applies at once and has no dialog close).
- The collect-mode → pattern flip (Single → `protocol`, Repeat/Loop → `random`) is not done; it belongs to the
  capture UI (DESIGN.md row "Demo pattern flips…").
- `set_demo_pattern` with the pattern already set still rebuilds the channels and drops the samples
  (`switch_demo_pattern` runs before the "pattern changed" check); PXTOOL does nothing then. The decoders and their
  annotations stay, so the waveform shows annotations over no data until the next capture. Found by the FEAT-003
  tests (they capture again when there is no data); not changed here.

## Decoders panel
PXTOOL's decode dock (`pv/dock/protocoldock.cpp`, `protocolitemlayer.cpp`) and its options dialog
(`pv/dialogs/decoderoptionsdlg.cpp`, `pv/widgets/decodergroupbox.cpp`), against the Decoders panel
(`DecodersPanel.tsx`) and the Protocol panel (`ProtocolPanel.tsx`).
### Parity
| PXTOOL function | Status | PXStudio | Note |
|---|---|---|---|
| Add decoder (+, keyword list, Both/C/Py filter) | redesigned (existing) | Command popover | no Python |
| Remove all with confirmation | done (existing) | | |
| Item gear / delete | redesigned (existing) | card settings and trash buttons | |
| Item format combo | redesigned (existing) | Protocol panel's Number format, shown when it changes text | |
| Item progress `NN%` green/red | redesigned (existing) | state badge and progress bar | |
| `Out of Memory` on the item | done (new) | card error from `DecoderState.error` | the bridge reports `out_of_memory()`; the text is the bridge's English |
| Item label = top-of-stack name | redesigned | card title = decoder label (`1:I²C`), layers listed under it | the stack reads bottom-up |
| Channels only in the dialog | redesigned (new) | channel line on the card (`decoder:<id>:channels`) | the user asked to see the decoder's info |
| Options dialog: root channels and options | redesigned (existing) | inline editor | |
| Options of stacked layers (`DecoderGroupBox`) | done (new) | layer settings on the card, `Session.updateStackedDecoder` | |
| Layer show/hide eye, per-row show/hide eyes (gshow) | redesigned (new) | Rows popover on the card: a Switch per layer, a Checkbox per row, applied at once | visibility is a view setting, not a decoder setting |
| Decode range from cursors | done (existing) | | |
| Translate parameter names | not done | | row 70 |
| Waveform rows: shown gshow rows with annotations; hidden layer = "Unshown" row | done (new) | lanes from `DecoderState.lanes` | hidden layer lane is empty, no text |
| Protocol table, decoder chooser, lshow rows (`ProtocolList`) | redesigned (existing) | Protocol panel decoder Select and row filter | |
| Table click → show region | done (existing) | | no mark index |
| Nav: jump to the row at the view's left edge | done (new) | Protocol panel Locate button (`protocol:locate`) | the view does not move |
| Search prev/next with count; export | done (existing) | | |
| Map zoom (fixed / fit) | not done | | row 76 |
### Redesigns and why
- Channel line: PXTOOL shows a decoder's channels only inside its options dialog. The card lists them under its
  title (`SDA → 0 · SDA`, in the decoder's channel order), so what a decoder reads is visible without opening
  anything; the user asked for the decoder's information in the panel.
- Rows popover instead of eye buttons in the options dialog: showing a row is a view setting that applies at once,
  so it does not belong in a dialog with Apply. A `list-filter` button on the card opens a popover with a section
  per layer (a Switch for the layer, a Checkbox per waveform row with its annotation count). A hidden layer's rows
  are disabled, as PXTOOL draws a hidden layer as one row whatever its rows' flags are. There is no `eye` icon in
  `src/ui/icons.ts` (owned by the other workflow), and a switch and checkboxes say on/off more plainly than eyes.
  Its trigger is a `DropdownMenuTrigger` drawn like the card's icon buttons, as every popover trigger in the app is.
- Stacked layer settings: PXTOOL stacks one `DecoderGroupBox` per layer in the dialog. Each layer row on the card
  has its own settings button that opens the same inline editor as the decoder's, under that row, with Cancel and
  Apply. One editor is open per card: opening a layer's closes the decoder's and the other way round; while a
  required channel is missing the decoder's editor stays open and the layer buttons are off.
- Locate: PXTOOL's nav button scrolls the protocol table to the row at the view's left edge. Locate selects the
  first annotation that starts at or after the left edge (in the list's order: time for All rows, the row's own
  order for one row) and scrolls the table to it; it does not move the waveform (`DataTable.select` does not call
  `onSelectionChange`, so the row's show-region does not run).
### Motion inventory
| What moves | Motion |
|---|---|
| Rows popover opens and closes | nsh-shadcn's popup transition; NSH skips it with reduced motion |
| Switch and Checkbox toggles | the controls' own state transitions |
| Lanes appearing and disappearing on the waveform | none: the lanes relayout at once |
| Layer settings editor appears and leaves | in place, no height animation |
| Locate | the table scrolls at once and the selection fills without animation |
| Channel line text | replaced without animation |
## Requests for the orchestrator

- `src/shell/RemoveDecoders.test.tsx` moved to `src/features/decoder/RemoveDecoders.test.tsx` and rewritten for
  the demo's four starting decoders. Its old header said it lived in `src/shell` only because the decoder folder
  was not editable then. This is the only `src/shell` change of this workflow.
- FEAT-002 makes small planned edits to `src/waveform/lanes.ts` (`shownRows` reads the decoders' waveform lanes)
  and to the `DecoderState` stand-in of `src/waveform/TraceHeaders.test.tsx`.
- Tests elsewhere that assumed the demo starts without decoders may need the same fix as the Rust tests
  (remove the demo's decoders first); a failing one in a file this workflow does not own is listed here.
- Integration run (`nsh test`, all files): every test passes except `src/shell/Shell.test.tsx` (not owned here).
  Its runner aborts with `Assertion failed: (list_empty(&rt->gc_obj_list)), function JS_FreeRuntime, file
  quickjs.c` and reports 0 tests; with `--filter` only its first test, "the shell shows the title bar, toolbar,
  waveform and status bar", does it. That test ends right after `waitFor("id:waveform")`, a few milliseconds
  after "Demo Device" shows, while the core is still starting ("Starting", "0 channels") and is now also loading
  the demo's four decoders. The engine is freed with objects still alive. Checked on a copy of 7c0ac95 (this
  branch's base): with base TSX and this branch's core the abort happens; with the decoder load turned off it
  does not, and a test that waits 5 ms or more after the waveform shows, or until the decoder lanes show, passes.
  So the leak is in the engine teardown while startup state arrives, which the decoder load makes reachable.
  Request for the owner of `src/shell`: let that test wait for the started core before it ends, as the next test
  does (`await app.waitUntil(() => app.texts().some((t) => /^[1-9]\d* channels$/.test(t)), { timeout: 150000 })`
  after `waitFor("id:waveform")`).
- `src/features/waveform/EdgeNav.test.tsx` failed once in two full runs (it passes alone): after the second
  capture the waveform still showed the old "Search hit at sample …". `src/features/search/state.ts` ends the
  marker only when a reader sees `core.running()` true; under the full run's load the app can read the capture
  only after it stopped, so no new capture is counted. The demo's decoders add decode events in that window.
  Not changed here (the search state is outside this workflow); a capture counter in `CaptureStatus` would let
  the scope follow captures without seeing the running state.
