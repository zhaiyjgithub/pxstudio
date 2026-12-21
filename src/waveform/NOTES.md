# Notes: src/waveform

## i18n parity

Every user-visible text here goes through `t()` with `en.ts` and `zh-CN.ts` keys: trace header labels and menu, lane labels (Math), the default waveform label, height choices (Auto). English text equals the former literals. `src/i18n/Panels.test.tsx` pins zh-CN and checks the header menu, waveform menu, Scope and Function labels.

### Open points

- Units stay as written (V, mV, µs, Hz, dB, %); only the `/div` suffix is routed (`wave.perDiv`).
- Math operation symbols (+ − × ÷) are language independent.

## Motion inventory (FEAT-003)

| Element | Motion |
| --- | --- |
| Search hit marker (line and ruler triangle) | None. It appears and moves like a cursor line: a frame draws it where the hit is. |
| Value axis labels and ticks, Out of range label | None. Drawn by the renderer in the lane; they follow the lane's V/div and offset on the next frame. |
| Measurement tooltip (row 58) | Not built (see Open points). |

## Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Search cursor line and hit marker (rows 48, 84) | One marker for the search hit: a line in a tint of the cursor color and a small triangle in the ruler. It is not a numbered cursor, so it does not take a cursor slot, and its state is the Search panel's hit. | PXTOOL draws the search position as a second kind of cursor. A tinted line with a ruler triangle reads as a hit and cannot be confused with the user's cursors. |

## Parity

| Row | What | Status |
| --- | --- | --- |
| 48 | Search cursor line and hit marker | Done: `marker` prop (a sample) drawn by `scene.rs`; `WaveformPanel` passes the Search hit. Pixel test `search_marker_line_lands_on_its_column_and_is_absent_when_null`; headless test `src/features/waveform/Marker.test.tsx`. |
| 84 | Search cursor marker in the waveform | Done with row 48. The waveform's accessibility value says `Search hit at sample N` (`wave.searchHit`). |
| 124 | Value axis, "Out of range" label | Done: a lane's `axis` (`{ min, max }` volts at its bottom and top, from `channelAxis` of the channel's V/div and offset) gives tick labels (`0 V`, `500 mV`) at the lane's left edge; the `outOfRange` prop (`wave.outOfRange`, en and zh-CN) is drawn at the lane's top right, in the trigger color, when a column reaches either end of the channel's range. Pixel test `analog_lane_value_axis_and_out_of_range_label`, unit tests in `axis.rs`, `src/waveform/Axis.test.tsx`. |
| 58 | Floating measurement tooltip toggle | Not built: see Open points. |

## Open points

- Row 124: the axis range assumes ten vertical divisions and the zero line at `(offset - offsetMin) / (offsetMax - offsetMin)` of the lane, from `ChannelConfig`. It is not checked against a real scope's data (only the demo device was available). The core's columns are fractions of the channel range, not volts, so a wrong assumption shifts the labels, not the trace. "Out of range" shows when any column reaches the first or last value of the range (a saturated sample), which also happens for a signal that only touches the end.
- Row 58: the hover answer (`Session.hitTest`) carries the sample and the cursor under the pointer, not the value of the lane under it. A tooltip with the lane's value needs it from the core (below), so no toggle, command or menu entry was added.

## Requests

- `ext/pxstudio-core`: for row 58, `Session.hitTest(x)` (or a new accessor) should also return the lane's value at the sample (volts for analog and dso channels, the level for logic channels), for the channel under the pointer's y. The renderer's `hoverX` prop is x only; a `hoverY` prop (or the tooltip as TSX over `onMouseMove`) would pick the lane.
- `src/features/search/state.ts`: `answers` is a `linkedSignal` per `createSearchState` call, and `kept` is a plain object, so one instance does not see another's `answer()`. `WaveformPanel` therefore builds a fresh state whenever a search ends (`busy` changes) or the device or capture changes. A hit is not removed at once by Clear (`setPattern("")`), by a new pattern, or when Search All lists hits with `current: null` before a `show` (it follows at the end of the search). Request: a module-level `signal` for `current` (set in `answer` and `setPattern`) exported as `searchHit()`; then `WaveformPanel` reads it and the workaround goes.
