# Measure: notes

## Time origin (item 1, parity row 35)

### Motion inventory

None. The origin control is a Select that changes text; times and the ruler labels are numbers and
are not animated (tabular numerals). The ruler's `T` flag appears and disappears with the choice,
without a transition.

### Behaviour

- The user chooses **Capture start** or **Trigger** in the Measure panel (Select `measure:origin`)
  or with View > Time from Trigger. The choice is a UI preference kept in Storage
  (`pxstudio.measure.v1`).
- The origin in use is the trigger only when the capture has one (`viewState().triggerSample`);
  without a trigger the Select is disabled, reads "Capture start", and a note says why.
- From the trigger, times are `(sample - trigger) / rate`, negative before it with a real minus sign.
  Applies to cursor times, the pulse card's "At" time, the status readout (it shows
  "Times count from the trigger" next to the numbers) and the ruler labels.
- Distances between cursors do not depend on the origin and are unchanged.
- Typed cursor times are read with the origin (negative values allowed from the trigger).
- Renderer prop `timeOrigin` (`"start"` | `"trigger"`) shifts the ruler and draws a `T` flag on the
  trigger line, using the trigger palette token.

### PXTOOL UI | Redesign | Reason

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Times shift by the trigger implicitly in DSO mode (`cursor.cpp has_hoff`) and `T` marks the ruler (`ruler.cpp:558`) | An explicit origin choice in the Measure panel and the View menu, with a note | The user sees and picks what zero means |

### Parity

| Row | State |
| --- | --- |
| 35 Trigger-relative time in ruler and cursors | Done for logic captures: ruler, cursor times, pulse time, status readout |

### Open points

- DSO `trig_hoff` (the horizontal trigger offset) is not part of the origin; the origin is the
  trigger sample (`trig_index`). Needs a DSO device to check against PXTOOL.
- The headless tests run on the demo device, which gives no trigger sample. The enabled path
  (switching to Trigger) is covered by the pure formatting tests and the renderer pixel test; the
  Measure test exercises the switch when the capture has a trigger. A hardware capture with a
  trigger is needed to see it end to end.

## Edges card (item 2, parity row 59)

### Motion inventory

None. The card's numbers change with the cursors and are not animated (tabular numerals).

### Behaviour

- The Measure panel has an Edges section: a logic-channel Select (its own, apart from the pulse
  channel) and a card with rising, falling and total edge counts between the cursor pair
  `cursorRegion` picks (the active cursor and the next one; the previous one for the last).
- Counted by `Session.countEdges(channel, start, end)`, which calls `pv::model::count_edges`
  (PXTOOL `LogicSignal::edges`, `get_nxt_edge` loop). Either order of the two samples gives the same
  result. An edge is counted at the sample where the new level starts, after the earlier sample and up
  to the later one. `valid` is false when the range goes past the last sample or the channel has no
  data; the card shows "—".
- Counted again when the channel, either cursor or the capture changes. Not counted while a capture
  runs (the core refuses; the card shows "—").
- The card's description gives the two times with the chosen time origin.

### PXTOOL UI | Redesign | Reason

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Edge rows with two cursor buttons each, a channel combo and a `r/f/total` text (`measuredock.cpp`) | One Edges card on the active cursor pair with labelled Rising, Falling and Total rows | No cursor-picking popups: the pair is the one the waveform already highlights; labels replace the slash-separated text |

### Parity

| Row | State |
| --- | --- |
| 59 Edges between cursors on a channel | Done on logic captures. One card for the active pair; PXTOOL's several rows (up to its limit) are not kept |

### Open points

- Several edge rows at once (PXTOOL allows a list) is not built; the card follows the active pair.
- Tests: `ext/pxstudio-core/tests/edges.rs` checks counts against the pattern search's rising and
  falling hits; the ctest `pxcore_session` compares `count_edges` with a raw sample scan. No
  hardware needed.
## Y cursors and X/Y pairs (item 3, parity rows 46, 60, 117, 125)
### Motion inventory
None. Y cursor lines appear, move and go with the data they mark, without a transition. A drag on
a level line moves it 1:1 with the pointer, with no inertia and no easing; the Measure panel's
levels, ΔV, Δt and 1/Δt are numbers that change in place (tabular numerals, not animated).
### Behaviour
- Naming: X cursor = time (vertical line, the existing cursors), Y cursor = voltage (horizontal
  line on an analog or oscilloscope lane). PXTOOL uses the opposite words (its "Add Y-cursor" is the
  time cursor, "Add X-cursor" the voltage pair, `xcursor.cpp`).
- State is Rust's (`ext/pxstudio-core/src/ycursor.rs`): `(key, channel, volts)` in
  `ViewState.yCursors` and the renderer's `RenderView.y_cursors`. Session methods `addYCursor`,
  `moveYCursor`, `removeYCursor`, `clearYCursors`. `addYCursor` refuses a channel that is not an
  enabled analog or oscilloscope channel. Every change wakes the renderer and the view state.
- Cleared at the start of a capture, on a device change or detach, and on a mode change; a change
  of the signal list drops the cursors whose channel is gone or changed kind (oscilloscope ↔ analog).
- The pointer: `hitTest(x, y, lanes)` and `dragStart(x, y, lanes)` take the analog lanes with a value
  axis as TSX lays them out (`yLanes` in `src/waveform/lanes.ts`, scrolled). The volts at a row follow
  the renderer's mapping (the lane less a 10% pad at both ends). A Y cursor within 5 points of the
  pointer's row on its own lane is picked up; when a time cursor is in reach too, the nearer wins (a
  tie goes to the time cursor). `dragMove(dx, dy)`: the level moves `dy` points 1:1 and stops at the
  axis' ends. Over a pad, the pointer's volts stop at the axis' end.
- The renderer draws each Y cursor on its channel's lane (only lanes with an axis): a dashed line in
  the `cursor` token and a flag at the right edge (`Y1 1.25 V`, background-token text), clipped and
  scrolled with the lane. A level outside the axis is not drawn.
- Waveform context menu: "Add X Cursor" (was "Add Cursor Here"), "Add Y Cursor" only over an analog or
  oscilloscope lane with an axis (at the pointer's volts), "Remove X Cursor" / "Remove Y Cursor" when one
  is under the pointer. A Y cursor added or picked up becomes the active cursor; Delete (and Backspace)
  removes the active cursor, time or voltage (`activeCursor` / `activeYCursor` in `cursors.ts`, at most
  one set).
- Measure panel, shown while an analog or oscilloscope channel is on: a "Y cursors" section (add at
  0 V, or the middle of the range when 0 V is outside it; clear), one row per cursor (`Y1`, channel
  name, a typed level field that takes `1.25`, `250 mV`, `-0.5 V`, a bare number in the unit shown,
  kept inside the channel's range; remove), "Voltage distance" rows (ΔV of each cursor and the next
  higher one on the same channel), and a "Cursor pair" card: ΔV of the pair `yPair` picks (the active
  Y cursor and the next one up, else the first channel with two) with Δt and 1/Δt of the time cursor
  pair `cursorRegion` picks, "—" for a missing half. Same in oscilloscope and analog (DAQ) mode.
- The status readout adds `ΔV 1.25 V` while a Y pair exists.
### PXTOOL UI | Redesign | Reason
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| "Add Y-cursor" adds a time cursor, "Add X-cursor" a voltage pair (`viewport.cpp`, `xcursor.cpp`) | X = time, Y = voltage, in the menu and the panel | The axis a line measures names it; PXTOOL's names are swapped against that |
| An X-cursor is a pair of levels with a per-channel ladder of labels beside the trace, dragged by its handles | Single Y cursors per channel with a flag at the lane's right edge; ΔV between neighbours in the Measure panel | One line is one value, like the time cursors; the numbers sit in one place instead of over the trace |
| Voltage read-outs only in DSO mode | The same rows and pair card in oscilloscope and analog (DAQ) mode | Both modes have volts per division |
| Δt and frequency of a cursor pair and ΔV live in separate places | One "Cursor pair" card with ΔV, Δt and 1/Δt | The X/Y pair is read together |
### Parity
| Row | State |
| --- | --- |
| 46 Context menu Add X / Add Y cursor | Done: Add X Cursor, Add Y Cursor over analog/DSO lanes, Remove X / Y Cursor |
| 60 Y cursors (voltage), X/Y pairs | Done in Rust (not pxcore's `XCursor`); single cursors, pair read-out in the panel |
| 117 X/Y cursors with voltage and frequency | Done: ΔV, Δt, 1/Δt card |
| 125 Cursor measurement X and Y | Done for DSO and analog (DAQ) mode |
### Open points
- Y cursors are not saved with a session file (PXTOOL does not save its X-cursors either).
- A Y cursor keeps its volts when the channel's volts per division or offset change; it may then
  leave the axis and is not drawn until it is back in range (the panel still lists it).
- The math lane has no value axis, so it takes no Y cursors.
- Hardware: true oscilloscope vertical values need a scope; the demo DSO and the demo data logger
  are the headless stand-ins (`YCursors.test.tsx`, `ext/pxstudio-core/tests/ycursor.rs`).
