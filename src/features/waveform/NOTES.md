# Waveform panel: notes
## Y cursors in the context menu (FEAT-002 item 3, parity row 46)
### Motion inventory
None. The context menu is the platform's; the cursors it adds appear without a transition.
### Behaviour
- The menu reads the hit test at the pointer (`Waveform.tsx` passes `x`, `y` and the analog lanes
  with a value axis, scrolled): "Add X Cursor" always; "Add Y Cursor" only over an analog or
  oscilloscope lane with an axis, at the pointer's volts; "Remove X Cursor" / "Remove Y Cursor" when
  one is within 5 points; then Clear Measure Point, Zoom to Selection, Zoom to Fit as before.
- A drag picks up a Y cursor near the pointer's row (`onYCursorPick`, the active cursor for
  Delete) or else the time cursor near its column; see `src/features/measure/NOTES.md`.
### PXTOOL UI | Redesign | Reason
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| "Add Y-cursor" (time) and "Add X-cursor" (voltage) everywhere on the view | "Add X Cursor" (time) everywhere, "Add Y Cursor" (voltage) only over a lane with volts | Names follow the axis; a voltage cursor is offered only where a voltage exists |
### Parity
| Row | State |
| --- | --- |
| 46 Context menu Add X / Add Y cursor | Done |
### Tests
`src/features/measure/YCursors.test.tsx` (menu items over DSO, analog and logic lanes, Delete,
drag), `src/i18n/Panels.test.tsx` (Chinese labels).
