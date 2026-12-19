# Measure and cursors (P5)

The orchestrator folds this file into DESIGN.md.

## What it is

- `MeasurePanel` (`measure` sidebar panel): the cursors (time, Δ between neighbours and 1/Δ, jump, remove, clear, add at the view centre) and the pulse measurement card (width, period, frequency, duty as numbers with units, channel and position, how to set and clear the measure point).
- `MeasureReadout`: a compact one-line readout of the same numbers for use without the panel open.
- Waveform context menu (`WaveformPanel.tsx`): "Add Cursor Here", "Remove Cursor", "Clear Measure Point" while one is set, "Zoom to Fit".
- State stays in Rust: cursors and the measure point come from `viewState()`, measurements from `Session.measurements()` (re-read when the measure point or the capture changes). The feature holds only UI state (the channel chosen for "measure at cursor").

## Readout placement (for the orchestrator)

`<MeasureReadout core={core} />` from `src/features/measure/MeasureReadout.tsx`. It is meant for the status bar: put it in `StatusBar.tsx` after the sample rate text, before the flex spacer. It is a `flex-row` of `text-xs tabular-nums` texts, `h-full`-neutral, and renders nothing while there are no two cursors and no measure point, so the bar does not jump. Its root has `testID="measure-readout"` and the accessibility label "Measurements".

## Motion inventory: measure

| Change | Motion | Reduced motion |
|---|---|---|
| Cursor row added / removed | None: a data row appears in place (the cursor line itself is drawn by the waveform renderer; design 6.4's "new cursor" draw-in belongs to `ext/pxstudio-wave`, see open points) | Same |
| Cursor time, Δ, measurement numbers change | None: numbers are never animated (they change while dragging a cursor and with every capture) | Same |
| Icon buttons (add, jump, remove, clear, measure here) | `IconButton`'s press scale and wash (`motionClass.press`) | `motion-reduce` variants of the class set |
| Channel Select open / close | `ui/Select` popup transition (fade, scale, 150 ms) | NSH skips it |
| Measure card appears / disappears | None: it swaps with the "no measure point" hint in place | Same |
| Context menu | The native menu | OS |
| Hint on icon buttons | `hint()` tooltip | NSH skips it |

## Redesign rows

| PXTOOL UI | Redesign | Reason |
|---|---|---|
| Measure dock: a table of hover strings (`"Width: 1.2us"`) filled when the mouse rests over a pulse | A measurement card of numeric values with units (width, period, frequency, duty) formatted by one helper, shown for the measure point that stays set | Hover strings cannot be read after the mouse leaves, copied or tested; the core returns numbers |
| Cursor times in a dock grid with a combo per cursor pair for the delta | One list: each cursor with its time, then the Δ and 1/Δ to the next cursor in time order | The pair combos needed two choices per delta; neighbours are what is read in practice |
| Cursors found by looking for the line in the waveform | A "jump" button per cursor that centres it at the current zoom | A cursor out of view is otherwise lost |
| Measurements only in the dock | `MeasureReadout` for the status bar | Sidebar redesign row: readable with the Measure panel closed |

## Open points

- Cursor times cannot be typed in yet (the list is read-only). A `NumberInput` per cursor in time units goes in when wanted; `Session.moveCursor` is ready.
- The measure point is set from a cursor (`Measure at cursor` with a chosen channel). Pulse measurement applies to logic channels; analog channels are not offered.
- Time is `sample / sampleRate` from the capture status, counted from the first sample (no trigger-relative time). Without a sample rate the rows show samples only.
- "New cursor" draw-in motion (design 6.4) is the renderer's, not done here.
- Open point for the orchestrator: a "Measure Pulse Here" context-menu item needs `y: e.position.y` added to `WaveContextMenu` in `src/waveform/Waveform.tsx` (one line, outside this feature's boundary) plus a lane lookup by y (`layoutLanes` gives each lane `y` and `height`). Left out here. No bridge change.
- A measure point set or cleared in one JS realm reaches another realm only through its next call that returns the view state (`view()` in `exports.rs` sets only the caller's signal; `setMeasurePoint` emits no core event). The app has one realm, so the UI is unaffected. The tests drive the measure point through the app's controls and read it back with a cursor moved onto itself. Same class as the sample-depth note in DESIGN.md.
- Not seen in a real window: `nsh run` fails to build on this machine (`nsh-testing 0.10.0` does not match `nsh-dev 0.10.1` in the cargo registry, E0004 `TestStep::PressButton`). A light and dark look is still owed.
