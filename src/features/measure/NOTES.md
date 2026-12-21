# Measure: notes

## Motion inventory: cursor time field

| Element | Motion |
| --- | --- |
| Cursor time field | None of its own: the Input's focus ring. A time that does not parse turns the border to the destructive colour at once. |
| Cursor moving after Enter | The cursor line in the waveform jumps to the new sample; no transition. |

## Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Cursor time is a label; a cursor moves only by dragging | The time in each Measure row is a field: type a time and press Enter | A cursor can be placed exactly. |

## Parity

| Row | Status |
| --- | --- |
| 62 Cursor times typed in | done: `CursorTime` in `MeasurePanel.tsx`, `Session.moveCursor`, `parseTime` in `format.ts` |

## Behaviour

- Accepts `40 µs`, `40us`, `1.5 ms`, `2e-5 s`. A bare number takes the unit the field showed. Without a sample rate the field takes a whole number of samples.
- The time rounds to the nearest sample and is limited to the last sample of the capture.
- Text that is not a time changes nothing. Leaving the field puts the cursor's time back.

## Open points

- The Distance rows (Δ) are still read-only.
