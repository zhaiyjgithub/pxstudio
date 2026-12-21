# Notes: src/features/waveform

## i18n parity

Every user-visible text here goes through `t()` with `en.ts` and `zh-CN.ts` keys: the waveform context menu, scroll bar labels, Spectrum and XY plot labels. English text equals the former literals. `src/i18n/Panels.test.tsx` pins zh-CN and checks the header menu, waveform menu, Scope and Function labels.

### Open points

- Units stay as written (V, mV, µs, Hz, dB, %); only the `/div` suffix is routed (`wave.perDiv`).
- Math operation symbols (+ − × ÷) are language independent.
## Parity (P5 FEAT-004)
| Matrix row | Status | Notes |
| --- | --- | --- |
| 47 zoom to selected region | Done | View > Zoom to Selection (`view.zoomRegion`) and the waveform context menu item call `zoomRegion` (`features/measure/cursors.ts`): `Session.showRegion` between the active cursor and the next one (the one before it when the active is the last; the first pair when none is active). Disabled with fewer than two cursors. Tested through the menu in `Shell.test.tsx`; the context menu is a native popup the harness cannot open, so its item shares the same function and `disabled` rule untested. |
| 46 context menu cursor variants | Partial (stopped) | The menu already has Add Cursor Here (an X cursor) beside Remove Cursor, Clear Measure Point, Zoom to Selection and Zoom to Fit. Add Y cursor is not built: the session has no Y cursor API. |
### Requests
- `ext/pxstudio-core`: a Y (voltage) cursor API on `Session` (add, move, remove, listed in `ViewState`) and the renderer's drawing of it. Then the waveform context menu gets "Add Y Cursor Here" (row 46).
