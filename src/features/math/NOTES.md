# Function panel: Math, FFT and Lissajous (XY)

Written before the UI code. DESIGN.md and docs/parity-matrix.md are not edited by this
work; the lines they need are under "Requests".

## Motion inventory

| Surface | Motion | Decision |
| --- | --- | --- |
| Spectrum view | none | The data changes at the capture rate. The renderer draws every frame from the core's data, so nothing is animated. |
| XY view | none | Same reason as the spectrum. |
| Math lane and its data | none | Same reason. The lane's header appears with the lane, without a transition. |
| Spectrum view appearing or disappearing | none | A fade or slide would resize the render surface every frame (the time view above it changes height). It appears and disappears at once. |
| XY view replacing the time view | none | The same swap without a transition: the surface changes size and content together. |
| Cards of the Function panel | the components' own motion | Switch, Select, Slider and Button use the nsh-shadcn motion. The cards add none. |
| Enable switch and disabled controls | the components' own motion | Controls turn disabled at once when their function is off or unavailable. |

## Redesigns

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Modal Math, FFT and Lissajous dialogs with OK and Cancel | Three cards in one Function sidebar panel; every control applies at once | A modal hides the waveform it changes. Live controls show the effect while the user chooses, and the core validates each change. |
| FFT window picture hint | A text list of the five windows | The picture explained little and needed a custom drawing. The names are the same as in PXTOOL. |
| Entry in the trigger bar's Display menu | Sidebar panel with an activity bar icon | One place for the three functions instead of a menu entry that opens a dialog for each. |
| Math sources and operation in a dialog | Select controls that list only the enabled oscilloscope channels, from the bridge | The user cannot pick a channel that is off. The lists come from the core, not from constants in the UI. |
| FFT enable that turns the other channels' FFT off silently | One source Select; moving it moves the FFT | The state is visible and there is one control for it. |
| Lissajous percent slider with a text label | Slider with a number readout between `percentMin` and 100 | The bridge states the minimum. |

## Where state lives

Decision 2 of the plan: Math, FFT and XY settings live in the pxcore model and are read through
`Session.functions()`. The FFT zoom (`scale` and `offset`) is an attribute of the spectrum trace
and is read in the same accessor; the renderer reads the data and the zoom itself every frame.
The UI keeps no copy of them. This deviates from "viewport in Rust" only in that the zoom is
the trace's, not the session viewport's. The one UI-owned value is whether the Function panel is
open, which is the shell's.

## Parity

| PXTOOL function | Status | Note |
| --- | --- | --- |
| FFT: enable, length, interval, source, window, DC ignored, Y mode, dBV range (matrix row 119) | done | All eight settings in the FFT card. The spectrum view sits under the time view at 40% of its height (at least 160 points). Zoom: wheel, Shift + wheel pan, drag pan, double click or the Reset zoom button fits. |
| Math channel: add, subtract, multiply, divide, two sources (row 120) | done | Math card. The lane follows the traces and is as tall as an analog lane. |
| Lissajous: X, Y, percent (row 121) | done | Lissajous card. The XY view replaces the time view, as in PXTOOL. |
| FFT viewport measure cursors (the frequency and amplitude cursors of the spectrum viewport) | not done | The spectrum view draws a delta-frequency label and a hover readout; there are no cursors on it. |
| Math V/div dial and zero drag in the lane | partial | The V/div is a Select in the Math card. `setMath` accepts `zero`, but dragging the zero line in the lane is not wired. |
| FFT hover readout | done | The spectrum view draws it from the pointer position; `Waveform` passes the pointer's x for every view. |
| Math, FFT and XY in logic mode | not applicable | They need oscilloscope mode. The panel shows an empty state otherwise. |

## Open points

- Hardware only: no DSO hardware was available. All tests run on the demo oscilloscope.
- FFT measurements (peak frequency, THD) are not in the bridge.
- The math lane's envelope at wide zoom is the renderer's analog envelope; its accuracy at the
  widest zooms was not checked against PXTOOL.
- The spectrum's split size is fixed at 40% and cannot be dragged.
- Dragging the math zero line and a V/div dial on the lane are not built (see Parity).
- While Lissajous is on, the time view's trace headers, scroll bars and cursors are hidden.

## Requests for the orchestrator

- `src/shell/commands.ts` and `menu.ts`: menu items "Function > FFT", "Function > Math" and
  "Function > Lissajous" that open the Function panel (and toggle the function), plus shortcuts.
- DESIGN.md: the motion inventory and redesign rows above, and the placement of the three views.
- docs/parity-matrix.md rows 119, 120 and 121: status done, with the notes in Parity above;
  neighbours: FFT measure cursors not done, math zero drag partial.
