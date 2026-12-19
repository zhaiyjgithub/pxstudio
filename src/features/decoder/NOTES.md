# Decoders and protocol list (P5)

For the orchestrator to fold into DESIGN.md. Code: `src/features/decoder/`.

## What it is

- **Decoders panel** (sidebar, `src/features/decoder/DecodersPanel.tsx`): an "Add decoder" popover (a searchable
  `Command` over `Decoders.list()`), the session's decoders as cards (state, progress, settings, remove), and a
  draft card while a new decoder is being set up.
- **Protocol panel** (bottom dock, `src/features/decoder/ProtocolPanel.tsx`): a decoder chooser, a row filter, and
  a `DataTable` of the chosen decoder's annotations paged from Rust (`Session.annotations`). Selecting a row shows
  its samples in the waveform (`Session.showRegion`).
- The chosen decoder is shared between the two panels (`selection.ts`, a module signal: UI state, not core state).
  Adding a decoder or pressing a card chooses it for the list.

## Motion inventory

| Change | Motion | Reduced motion |
|---|---|---|
| Add-decoder popover open / close | nsh-shadcn's popup transition (fade, 95% scale, slide, 150ms) | NSH skips it |
| Command list hover, keyboard highlight | nsh-shadcn's `accent` wash | Instant |
| Decoder card added / removed | No motion: the list reflows at once (rows of a data list; no keyed enter/leave in nsh/base) | Same |
| Card settings open / close | The editor appears or leaves in place, no height animation (nsh/base has no height transition for a plain view) | Same |
| Progress bar while decoding | `Progress` value follows the core's progress events; no easing (it changes many times a second) | Same |
| State badge changes (Decoding → Ready, Needs channel, Error) | Replaced without animation | Same |
| Select, Checkbox, NumberInput, Input hover and focus | The ui controls' own washes and rings (`instant`) | Instant |
| Remove button hover and press | Icon button wash `instant`, scale 0.95 `fast` | Instant, no scale |
| Protocol row hover | `muted/50` wash, `instant` (DataTable) | Instant |
| Protocol row selection | Fill changes without animation; the waveform's own `viewMix` animation (240 ms) zooms to the region (the core animates `showRegion`) | The view jumps |
| Paging while scrolling | No motion: rows are reused cells | Same |
| Progress fills, annotation counts growing during decoding | Numbers replaced without animation | Same |

## Redesigns

| PXTOOL UI | Redesign | Reason |
|---|---|---|
| Decoder options modal that reopened itself while required channels were missing | No modal. A decoder is set up in an inline card: channels (a Select of the device's channels each), options (a control per option kind). The card shows "Assign RX" while a required channel is empty and the Add button stays off. A decoder that arrives without a required channel (a session file) shows a "Needs channel" state with the same editor open | A modal that returns by itself blocks the capture; the missing channel is a state of the decoder, shown where the decoder is |
| Protocol dock built per-decoder rows with "C/Py" suffixes on names | One list driven by `Session.decoders()`; names are the decoder's name only (the C/Python split is an implementation detail and there is no Python) | The list follows session data; no label for a thing the user cannot choose |
| Decoder pick from a long menu / dialog list | A searchable `Command` in a popover: type "i2c" to find it; matches the short name, long name and id | Dozens of decoders; typing is faster than scrolling |
| Protocol list as a Qt table model with a separate row-visibility dialog | `DataTable` paged by `rowCount`/`dataStart`, a row filter `Select` (All rows or one annotation row) and a decoder `Select` | Same data, fewer dialogs; a million annotations scroll as a small table |
| Click on an annotation row moved the waveform by a custom jump | A selected row calls `Session.showRegion(start, end)` (animated zoom to the annotation) | The core owns the viewport; the UI sends one intent |
| Decoder settings edited by reopening a dialog | The card's Settings button opens the same editor inline; "Apply" re-adds the decoder with the new values | Settings stay next to the decoder's state |

## Open points

- The core has no "update decoder" call. Applying changed settings removes the decoder and adds it again, so it
  gets a new instance id and moves to the end of the list (and its waveform lane with it). An `updateDecoder`
  (keeping the id and the order) is the clean fix; it is a bridge change and not made here.
- `DecoderState` does not report the channel and option values a decoder runs with. The panel remembers what it
  added; a decoder that came from a session file (`loadDecoders`, `openFile`) opens its editor with the defaults,
  not its saved values. Fix: `DecoderState.channels` and `.options` in the bridge.
- `Session.annotations` without a `row` returns annotations row by row, not in time order. The protocol list
  therefore filters to one annotation row by default (the first row that has annotations), with an "All rows"
  choice that shows them row by row. A time-ordered merge across rows would need a core query.
- Annotation `texts` are shown as the longest text. The list has no search or export yet (the Search panel and
  file export are separate steps).
- Decoder channel assignment suggests a trace whose name equals the decoder channel's id or name (case
  insensitive); otherwise the channel is left unassigned.
