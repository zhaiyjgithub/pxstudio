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
