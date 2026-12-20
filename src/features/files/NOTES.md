# Files feature notes (P5): export options and cancel

## Motion inventory

| Element | Motion |
| --- | --- |
| Export dialog sections (Range, Channels, Rows, format options) | None of their own: they are part of the dialog and open with it (the nsh-shadcn `Dialog` defaults). The format options section appears or goes with the chosen format, without animation. |
| Range error and channel error lines | The `FieldError` text appears in place, no animation. |
| Progress card Cancel button | The `Button` press scale (`motionClass.press`); the card leaves as before. |
| "Export cancelled" | An nsh-shadcn info toast (its defaults). |

## Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| `StoreProgress`: start and end cursor `ComboBox`es and an Original / Compressed radio, in the progress modal before the write | One Export dialog with sections: Range ("From" and "To" selects listing "Start/End of capture" and each cursor with its time), Channels (a checkbox per logic channel that is on), Rows (a select: "Only where the data changes" / "Every sample", CSV only). | One dialog instead of a dialog then a modal; the choices sit with the format they apply to. |
| A second "format options" modal (`InputOutputOptionsDlg`) for ascii, bits, hex, analog, wav | The format's own options render inside the Export dialog under the format select, a control per kind (Switch, NumberInput, Select, Input) with the module's description. | No second dialog. |
| Channel subset | Added (PXTOOL has none). | Asked for by the task; the core builds a channel subset of the device instance for the output module. |
| The progress modal's Cancel | A Cancel button on the progress card; a cancel shows a neutral "Export cancelled" toast and no error card. | The card is already the write's place in the UI. |
| "Data range error" message box | The same text inline under the range, and Export is off. | No modal for a mistake the dialog can show. |

## Parity (docs/parity-matrix.md rows 95 and 97)

| PXTOOL function | Status | Note |
| --- | --- | --- |
| Export range between cursors (row 95) | Done | `ExportOptions.startSample` / `endSample`. The core now cuts at the sample (it used to send whole blocks). |
| Original / compressed rows (row 95) | Done for CSV | A per-export flag on `StoreSession`, not PXTOOL's persisted global. Only CSV reads it, so the control shows only for CSV. |
| Per-format options (row 95) | Done | `ExportFormat.options`; only the formats PXTOOL asks options for (ascii, bits, hex, analog, wav). The core's own options (csv `type`, srzip `filename`) are refused. |
| Channel subset (row 95) | Done | Logic only; not in PXTOOL. |
| Cancel a save or export (row 97) | Done | `Session.cancelTransfer`; the call rejects with code `cancelled` and the partial file is removed (also when Cancel lands while the core finishes the write). |
| Remember the last choices | Done | Original and each format's option values are kept in Storage (`pxstudio.files.export-choices.v1`). The range and channels are per capture and not kept. |

## Needs hardware

- DSO and analog exports: the range, channels and rows controls are hidden (logic only); the format options still apply. Not run on hardware.

## Open points

- A cancel that arrives after the core has fully finished (its 300 ms tail ended) cannot be taken back; the export then reports success.

## Shared with the decoder feature

- `Files.writeExternal(request)`: another feature's file (the protocol list) goes through the system save dialog in its own remembered folder (`dirs.protocol`) and the same progress card, with Cancel. `Files.capturedAt()` gives the capture's time for default names.
