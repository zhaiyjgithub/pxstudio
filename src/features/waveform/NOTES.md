# Waveform interaction notes

## Motion inventory
Written before the scroll bar code (FEAT-003); the header and picker rows are from FEAT-002.

| Element | Motion | Token | Reduced motion |
| --- | --- | --- | --- |
| Scroll bar thumb | color wash on hover (`bg-border` to `bg-muted-foreground/50`) | `motionClass.wash` (instant, ease-out) | `motion-reduce:transition-none` |
| Scroll bar thumb while dragging | none: it follows the pointer 1:1 with no easing, so it never lags the content | – | – |
| Scroll bar track press (page) | none: the view jumps one page | – | – |
| Scroll bar thumb appears or disappears (content fits or not) | none: a state, not a transition | – | – |
| Lanes and headers scrolling | none: the renderer's `scrollY` and the header offset change in the same frame, so the two cannot drift apart | – | – |
| Trace header colour swatch | wash on hover, `pressClass.icon` on press (ColorPicker) | `motionClass.wash` | `motion-reduce:` counterparts |
| Trace header rename field | appears in place of the name, no transition | – | – |
| Height change | lanes and header rows move to their new size at once | – | – |

## Redesign
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Channel name and colour changed through a header menu and a colour dialog | A header row per lane: the colour swatch opens a popover of swatches and a hex field; the name renames in place (double click, Enter or menu) | One place for what a channel looks like; no modal dialog for a colour |
| Row height as a menu of 1X..8X plus Auto, remembered per channel | Same choices in the header's context menu with a check on the current one; Auto fills the free height | Same function, the current choice is visible |
| Scroll bars with arrow buttons | Slim track and thumb from theme tokens, no arrow buttons; arrow keys, Page Up/Down, Home and End scroll when the bar has focus | The arrows repeat what the wheel, the drag and the page keys do; the bar stays narrow (12 pt) |
| One vertical bar over everything | The vertical bar starts below the ruler and scrolls only the lanes and their headers | The ruler and cursor flags stay visible |
| Wheel scrolls lanes when they overflow | Wheel keeps zooming; Alt + wheel and the bar scroll the lanes | The wheel zooms in every waveform view; a mode that depends on content height surprises |
| Keys known from a help page only | Settings > Keyboard lists every key with Reset; menu items show the accelerator | One command list drives menu, keys and settings |

## Parity
Row numbers are those of `docs/parity-matrix.md` (not edited here).

| PXTOOL function | status | note |
| --- | --- | --- |
| 22 Change channel colour | done | Header colour picker, `Session.setTrace({color})` |
| 23 Row height Auto, 1X, 2X, 4X, 8X, reset one, reset all | done | Header context menu; stored in `Storage` (`waveform.rowHeights`), not in the session file (needs core). Auto is simplified: equal share of the free height, clamped 1X..8X |
| 24 Drag to reorder channels | needs core | `TraceInfo` has no view index |
| 25 Trace header strip | done | `TraceHeaders`: colour, name, V/div on dso and analog lanes, decode row titles |
| 41 Page up/down | done | `view.pageLeft` / `view.pageRight`, one view width through `setScaleOffset` |
| 42 Jump to zero (F7) | done | `view.jumpZero` |
| 43 Horizontal and vertical scroll bars | done | `WaveScrollBar` over `viewState` (horizontal) and a TSX `scrollY` with a renderer prop (vertical) |
| 49 Bare keys S I T D M R O, Left/Right, 0/1 + Up/Down | done | `bindCommandKeys`, `when: "notEditing"`. 0/1 + Up/Down step the V/div of channel 0 / 1 through `setChannelConfig` |
| 51 Add cursor at view centre | done | Ctrl+H on macOS, Mod+H elsewhere |
| 54 Delete cursor with Delete | done | Deletes the active cursor (last added, jumped to, or dragged) |
| 55 Previous / next cursor (F3 / F4) | done | Centres on it at the same zoom |
| 62 Cursor times typed in | not done | Not part of this step |
| 140-142 Session tabs, F5 / F6 | needs core | `session.prev` / `session.next` reserve the keys, disabled |

## Keys
Menu accelerators are the modified keys and F-keys; the rest go through `keymap.bind`. Every key can be changed in Settings > Keyboard.

| Key | Command |
| --- | --- |
| F1 / F2 | Start / Stop capture |
| F3 / F4 | Previous / next cursor |
| F5 / F6 | Previous / next session (disabled, needs core) |
| F7 | Jump to start |
| F8 / F9 / F10 | Zoom in / zoom out / fit (also Left / Right, Mod +, Mod -, Mod 0) |
| S, Mod+R | Start or stop (toggle) |
| I, Mod+Shift+R | Instant capture |
| Ctrl+H (macOS), Mod+H | Add cursor at the view centre |
| Delete, Backspace | Delete the active cursor |
| Ctrl+G (macOS), Ctrl+Alt+G | Measure panel |
| Mod+F | Search panel |
| Mod+G / Mod+Shift+G | Search next / previous |
| Page Up / Page Down | Pan one view width |
| T D M R O | Trigger, Decoders, Measure, Search, Device panels |
| 0 / 1, Up / Down | Pick channel 0 / 1's V/div; step it |
| Alt + wheel | Scroll the lanes (wheel alone zooms; Shift + wheel pans) |
| Arrows, Page Up/Down, Home, End on a focused scroll bar | Scroll that bar |

## Scroll bars (FEAT-003)
- Horizontal: `WaveScrollBar` under the waveform, aligned with it (a spacer as wide as the header column). Content is
  `width * maxScale / scale` pixels, the view `width`, the offset `viewState.offset`; a drag calls
  `Session.setScaleOffset(scale, offset)` with the zoom unchanged. It has no thumb when the whole capture is in view.
- Vertical: right of the waveform, below the ruler. `scrollY` is a signal in `WaveformPanel`, clamped to the lanes' end
  minus the view height (and again whenever the lanes get shorter). The headers translate by `-scrollY` inside a
  clipping view under the ruler space; the renderer gets `scrollY` as a prop.
- Renderer: lanes are built at their unscrolled y (the lane cache key does not change while scrolling), then moved up
  by `scrollY` and cut to the rows below the ruler; labels that would leave that band are dropped.
- The thumb is its own responder (1:1 drag from its position at the grant); the track is a second responder that pages.

## Open points
- Channel reorder (row 24) and persisted heights need core.
- F5 / F6 do nothing until the bridge has several sessions.
- Add Cursor (Ctrl+H on macOS) and Measure (Ctrl+G on macOS, Ctrl+Alt+G elsewhere) differ from PXTOOL because Cmd+H
  hides the app on macOS and Mod+G is Find Next; the orchestrator should confirm.
- Row heights are per channel index, not per device; switching device keeps them.
- The vertical scroll position is a view preference and is not stored.
- The scroll bar's arrow keys and track paging have no headless test (the runner has no focus call and a track press
  is not a press); the thumb drags do.

## Requests for the orchestrator
- `docs/parity-matrix.md`: mark rows 22, 23, 25, 41, 42, 43, 49, 51, 54, 55 done, 24 and 141 needs core, 62 unchanged.
- `DESIGN.md`: fold in the motion inventory, redesign rows and key table above.
- Core: a view index on `TraceInfo` (reorder), session-file storage for heights, several sessions for F5 / F6.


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
