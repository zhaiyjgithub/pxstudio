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
