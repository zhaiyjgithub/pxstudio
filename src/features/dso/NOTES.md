# Notes: src/features/dso

## i18n parity

Every user-visible text here goes through `t()` with `en.ts` and `zh-CN.ts` keys: channel cards, measurement table, scope empty state, coupling and measurement titles (getters in format.ts, read on use). English text equals the former literals. `src/i18n/Panels.test.tsx` pins zh-CN and checks the header menu, waveform menu, Scope and Function labels.

### Open points

- Units stay as written (V, mV, µs, Hz, dB, %); only the `/div` suffix is routed (`wave.perDiv`).
- Math operation symbols (+ − × ÷) are language independent.
## Measure picker (P5 FEAT-004, row 114)
### Motion inventory
`MeasurePicker` is a menu trigger and a line of numbers. The menu's open and close are the ui layer's; the numbers are not animated.
### Parity
| Matrix row | Status | Notes |
| --- | --- | --- |
| 114 measure item picker shown in the status area | Partial | `MeasurePicker.tsx` (ticked kinds kept in `pxstudio.dsoMeasure.v1`, `picker.ts`) with tests in `Picker.test.tsx`. It is not placed in the status bar yet (request below). |
### Requests
- `src/shell/StatusBar.tsx` (not editable here): render `<MeasurePicker core={core} />` from `src/features/dso/MeasurePicker` in the status bar while the work mode is oscilloscope (`core.dsoMeasurements().length > 0`), then set row 114 to done in `docs/parity-matrix.md`.
