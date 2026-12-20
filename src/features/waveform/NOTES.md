# Waveform interaction notes

FEAT-003 adds the motion inventory, redesign rows, parity rows and the final key table above this section.

## Needs core

- F5 / F6 (previous / next session tab): the bridge has one session. `session.prev` and `session.next` are defined
  (disabled) so the keys are kept and can be rebound; they do nothing until the core has several sessions.

- Channel reorder (drag a header to a new row): `TraceInfo` has no view index, so the order cannot be stored or
  drawn differently. Not done (matrix row 24).
- Row heights are a TSX view preference in `Storage` (`waveform.rowHeights`); saving them in the session file needs
  core (a per-channel height in the session).
## Trace headers (FEAT-002)
- `TraceHeaders` is a column left of the renderer, rows from the same `layoutLanes` result (same y and height).
  Rename: double click, Enter, or the context menu's Rename (`Session.setTrace({name})`); Escape or leaving the
  field cancels. Color: `ColorPicker` (`setTrace({color})`). Height: context menu > Height (Auto, 1X, 2X, 4X, 8X),
  Reset Height, Reset All Heights. V/div (read only) on dso and analog lanes from `core.channelConfigs()`.
- Auto: the free viewport height (below the ruler and decode lanes, minus fixed channels) shared equally by the Auto
  channels, clamped to 1X..8X of the lane's base size. Simplified: each Auto channel gets the same share, not a
  multiple of the base.
## Keyboard (FEAT-001)

- Menu accelerators: modified keys and F-keys of commands the menu lists. `bindCommandKeys` binds the rest with
  `keymap.bind`: bare keys with `when: "notEditing"`, the extra keys, and the keys of commands the menu does not
  list (`keymapOnly`).
- Add Cursor is Ctrl+H on macOS (Cmd+H hides the app), Mod+H elsewhere. Measure is Ctrl+G on macOS, Ctrl+Alt+G
  elsewhere (Mod+G is Find Next).
- DSO: `0` / `1` pick (again to let go) channel 0 / 1's V/div dial; Up / Down step it to the next larger / smaller
  `vdivsMv` through `setChannelConfig`. Up / Down do nothing while no dial is picked, so the arrows keep their
  other uses.
- Cursor jumps keep the zoom: they set the left edge with `setScaleOffset` (`showRegion` may widen the region).
