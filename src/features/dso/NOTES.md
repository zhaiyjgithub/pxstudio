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
