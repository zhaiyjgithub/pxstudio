# Waveform interaction notes

FEAT-003 adds the motion inventory, redesign rows, parity rows and the final key table above this section.

## Needs core

- F5 / F6 (previous / next session tab): the bridge has one session. `session.prev` and `session.next` are defined
  (disabled) so the keys are kept and can be rebound; they do nothing until the core has several sessions.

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
