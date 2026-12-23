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

## Requests for the orchestrator

- `src/shell/RemoveDecoders.test.tsx` moved to `src/features/decoder/RemoveDecoders.test.tsx` and rewritten for
  the demo's four starting decoders. Its old header said it lived in `src/shell` only because the decoder folder
  was not editable then. This is the only `src/shell` change of this workflow.
- FEAT-002 makes small planned edits to `src/waveform/lanes.ts` (`shownRows` reads the decoders' waveform lanes)
  and to the `DecoderState` stand-in of `src/waveform/TraceHeaders.test.tsx`.
- Tests elsewhere that assumed the demo starts without decoders may need the same fix as the Rust tests
  (remove the demo's decoders first); a failing one in a file this workflow does not own is listed here.
