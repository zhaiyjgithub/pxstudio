# DSO (oscilloscope)

## Bridge: timebase (FEAT-001)

- `sampleConfig()` has `timebaseNs` and `timebases` (ns, longest first, 1-2-5 steps from
  `SR_CONF_MAX_TIMEBASE` to `SR_CONF_MIN_TIMEBASE`). Both are empty/0 outside DSO mode.
- `Session.setTimebase(ns)` takes one of `timebases`. It sets the sample rate to
  `sample limit * 1e9 / (timebase * 10)` (capped by `SR_CONF_MAX_DSO_SAMPLERATE` per DSO
  channel), then `SR_CONF_TIMEBASE`, applies the rate when there is no data, and the view scale
  becomes `timebase * 10 / width` (PXTOOL `commit_hori_res`, `View::timebase_changed`).
  Rejected: outside DSO mode (InvalidState), during an instant capture (CaptureInProgress),
  a value not in the list (InvalidRequest). Allowed while a capture runs, as in PXTOOL.
- `ViewState::hori_knob` is installed in `init_core`: `viewZoom(+1)` selects the next shorter
  timebase, `viewZoom(-1)` the next longer one; the ends of the list stay put. Steps below 0.5
  do nothing (a wheel notch is whole steps).
- `viewFit` in DSO mode keeps scale = timebase*10/width and offset 0 (fix B1: it used the whole
  capture span before, which has no meaning for a scope).
- Pump: `DSV_MSG_DEVICE_DURATION_UPDATED` (6004) marks only config and view dirty.

## Tests

`ext/pxstudio-core/tests/dso.rs` covers the list, `setTimebase`, rejections, zoom steps, fit.
No ctest case: `test_session_headless.cpp` has a headless ViewState, but its demo session runs in
logic mode and a DSO zoom needs the bridge's `hori_knob`, so `dso.rs` is the test.

## Open points

- Hardware timebase limits (`MAX_DSO_SAMPLERATE`, channel sharing) need a real device.

## Bridge: channels, trigger level, auto set, measurements (FEAT-002)
All of these are plain data on `Session`; none is shaped after a panel.

### `channelConfigs()` / `setChannelConfig(index, patch)`
- `channelConfigs()` is an accessor: one `ChannelConfig` per DSO or analog channel, empty in
  logic mode. Fields: `index`, `kind` (`dso`/`analog`), `enabled`, `vdivMv` + `vdivsMv` (mV per
  division, ascending), `offset` + `offsetMin`/`offsetMax` (the zero line in device offset
  counts, 1 to 255 on the demo; the middle is the middle of the screen), `coupling` +
  `couplings` (`dc`/`ac`/`gnd`, the list the driver offers: DC and AC on the demo),
  `factor` + `factors` (probe attenuation), `autoSet` (an auto set runs on the channel).
- `setChannelConfig(index, {vdivMv?, offset?, coupling?, factor?})` takes only what changes.
  Every given value is checked before one is applied. Allowed while capturing (PXTOOL changes
  vdiv while the scope runs). Rejected: logic mode (`invalidState`), no such DSO/analog channel
  (`channelNotFound`), a channel that is off (`invalidState`), an instant capture
  (`captureInProgress`), a save running (`sessionBusy`), a value not offered (`invalidRequest`).
- Core: `DsoSignal::set_vdiv` (step like `go_vDialPre/Next` but by value, ends a running auto
  set of the vertical scale), `DsoSignal::set_zero_offset`, `AnalogSignal::set_zero_offset`.
  Coupling and factor go through `DsoSignal::set_acCoupling/set_factor`; analog channels write the
  device config directly (`AnalogSignal` has no setters, and its `_volts_per_div` belongs to the
  float-data display range, not to `SR_CONF_PROBE_VDIV`, so it is left alone).
- `SessionService::get_probe_config/set_probe_config` are not used: their double/int32 types do
  not match the core's uint64/byte configs.
- Probe factor list: no driver gives one (PXTOOL lets the user pick), so the bridge offers
  1, 2, 5, 10, 20, 50, 100, 200, 500, 1000 and accepts those. The demo starts at **1000**
  (`SR_V(1)` in `demo.h`; real devices start at 1), which scales every displayed voltage by 1000:
  a demo quirk, not a bridge bug.
- Pump: new `Dirty.probes` set by `ProbesChanged`, `SignalsChanged`, device messages and every
  `FrameEnded` (an auto set moves vdiv between frames; the same event also marks `trigger`).

### Trigger level and auto set
- `DsoTrigger.level` is the level in **mV at the probe input of `channel`**, with 0 the channel's
  zero volts (`hw offset`, the zero the measurements use): `(hwOffset - triggerValue) *
  vdiv * factor * 10 / (refMax - refMin)`. `levelMin`/`levelMax` (read only) are the levels the
  trigger value can take (6 % to 94.5 % of the screen, as `set_trig_ratio` clamps). The device
  resolves one offset count, so a level reads back within `vdiv * factor * 10 / 254`.
- `setDsoTrigger` applies `level` only when it differs from the level read last, so a form that
  sends back what it read (also after switching `channel`) leaves it alone; to move the level
  and switch the channel at once, send both with a level that differs. It is range-checked
  with the other fields before anything changes: out of range is `invalidRequest`, not clamped.
- `.dsl` files: `pxstudioTrigger.dso.level` is written; a file without it (older) keeps the
  device's level, and a file with it shows the saved level.
- `Session.dsoAutoSet(channel)` is `DsoSignal::auto_start` (PXTOOL's "Auto" button): while the
  scope runs it steps vdiv, the timebase (through `hori_knob`) and the trigger level after each
  frame until it settles or 10 s (`DsoSignal::AutoTime`) pass. `ChannelConfig.autoSet` is true
  meanwhile. Rejected: not DSO mode / channel off (`invalidState`), not running
  (`captureNotStarted`), instant capture (`captureInProgress`), no such channel
  (`channelNotFound`). On the demo the test saw it run until the 10 s limit.

### `dsoMeasurements()`
- Accessor: one `DsoMeasurement {channel, kind, value}` per enabled DSO channel and
  `DsoMeasurementKind`; `value` is `null` where PXTOOL shows `--`. Units: volts, seconds, hertz,
  percent, pulse count. Refreshed per frame (`DataUpdated`/`FrameEnded` mark `measures`);
  empty outside DSO mode.
- The list is the 20 types between `DSO_MS_BEGIN` and `DSO_MS_END` (the brief said 21): frequency,
  period, positive/negative duty, pulse count, rise, fall, positive/negative width, burst width,
  amplitude, high, low, rms, mean, peak to peak, max, min, positive/negative overshoot.
- Core: `DsoSignal::measure_value(type, double&)` mirrors the `get_measure` switch, so the text
  and the number cannot drift. ctest (`pxcore_session`, headless demo DSO capture) parses every
  `get_measure` text back and compares it with `measure_value`.

### Tests
`tests/dso.rs`: channel config (defaults, round trips, rejections without change, a channel
that is off, a change while running, analog mode, logic mode), trigger level (round trip, range
errors, other fields untouched on rejection, while running, saved in a `.dsl`), auto set (runs,
ends, refused when stopped / no channel / logic mode), measurements (20 per channel,
`peak to peak = max - min`, `frequency * period = 1`).

### Needs hardware / open
- Real vdiv and offset ranges, calibration and `hw offset` behaviour (the demo moves `hw offset`
  with the offset only at 200 mV/div and below), real `measure_valid` and measurement values.
- Hardware-logic devices use another trigger value range (`is_hardware_logic()`): the level
  mapping there is untested.
- The analog channel's `_volts_per_div` (display range for float data) is not tied to vdiv.
- A `.dsl` without a `level` key is handled in code (the key is read only when present) but is not
  tested on its own: the existing "old file" test removes the whole session entry.
