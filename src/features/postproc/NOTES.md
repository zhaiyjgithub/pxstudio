# Filter panel notes (P5): glitch filter and signal invert

Where it lives: a new sidebar panel, id `postproc`, title "Filter", icon `funnel`. Reason: PXTOOL gives
it its own dock, a per-channel table does not fit the Device panel, and the filter edits the captured
data rather than a device setting.

## Motion inventory

| Element | Motion |
| --- | --- |
| Status line text (Not applied, Applying, Applied, ...) | Text swaps in place, no animation. |
| Applying state | The nsh-shadcn `Spinner` beside the status text while the core runs the filter. |
| Apply, Clear | The `Button` press scale (`motionClass.press`). |
| Threshold and mode controls enabling when removal is switched on | The controls' own state wash (`motionClass.state`). |
| Rows | None. They are plain list rows. |

No raw timings are written; all come from `src/ui/motion.ts` through the `ui` components.

## Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| "How it works" group box | One help line under the header. | A box of text the user reads once does not need to be a titled group. |
| Channel grid with the columns Ch, Polarity, Glitch filter, Invert, Enable, Threshold, Mode | One compact row per channel: the name and index, an Invert switch, a "Remove glitches" switch, then threshold and mode that are disabled until removal is on. | A grid with two header rows and 7 columns does not fit a 320 pt sidebar. |
| Spin box with the suffix " smp" | `NumberInput` with the unit `smp`. | The shared control. |
| Apply and Clear in a button row below the grid | The same two buttons in a footer that stays visible while the rows scroll. | The result and the buttons stay together. |
| Rows only for channels with data | One row for every logic channel the device has, named as in the Device panel. | Same as PXTOOL; the panel lists the channels the filter can address. |

## Parity (docs/parity-matrix.md rows 87 and 88)

| PXTOOL function | Status | Note |
| --- | --- | --- |
| Glitch filter per channel: threshold 1 to 9999 samples, mode Both / High only / Low only (row 87) | Done | `Session.applyGlitchFilter`, `clearGlitchFilter`, `glitchFilter()`. |
| Signal invert (row 88) | Done | Part of the same config: one Apply covers both. |
| Status strings "Not applied", "Applying...", "Applied (n region(s) flipped)", "No glitches found", "No data", "Capture is running", "Filter unavailable for loop captures" | Done | |
| "No channels selected" | Done as a disabled Apply | |
| Nothing selected with a filter applied: Apply undoes it | Done | |
| Apply on a loop capture | Refused, as PXTOOL. | Differs from PXTOOL in one case: a loop-flagged capture that has not wrapped (the demo and loaded files count as stream captures) is filterable, see below. |

## Findings and open points

- `SessionService::set_glitch_filter`, `set_signal_invert` and `clear_signal_invert` return `ConfigNotSupported`;
  the parity matrix lists them as existing. The bridge calls `SigSession` and `data::GlitchFilter` directly, as PXTOOL's dock does.
- The demo device and loaded files are stream captures, so their snapshots are flagged "loop" and the filter
  would never run on them (it never does in PXTOOL). `LogicSnapshot::is_linear()` (not a loop capture, or one that has not wrapped)
  now gates the filter instead of `is_loop()`. Verified on the demo by `tests/glitch.rs` (invert swaps the edge lists, Clear restores them).
- The filter runs synchronously on the core thread. A very large capture blocks the core until it ends. PXTOOL uses a worker thread.
- The filter does not re-run decoders or the search results on its own: the decoders refresh on the data update, a search must be run again.
- Needs hardware: filtering a real buffer-mode capture.

## Requests for the orchestrator

- A menu entry and a shortcut for the Filter panel (`commands.ts`, `menu.ts`, `Shell.tsx` belong to p5-wave-ux).
- The sidebar shortcuts `mod+alt+N` need an eighth slot for this panel (it is the eighth sidebar panel).
- `DESIGN.md` and the parity matrix: rows 87 and 88 done; the service layer's glitch and invert calls are stubs, not the bridge's path.
