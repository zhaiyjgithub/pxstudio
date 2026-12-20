# Decoder feature notes (P5): protocol list export

## Motion inventory

| Element | Motion |
| --- | --- |
| Export popover (open, close) | The nsh-shadcn `Popover` defaults (fade and scale). No custom animation. |
| Export button disabled and enabled | The button's own state wash. |
| Progress | The files feature's progress card (unchanged), with its Cancel. |

## Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| `ProtocolExp` modal: a checkbox per row and a format combo, then the save dialog, then a progress modal | An "Export" button in the Protocol panel header opens a popover with the row checklist (with counts) and a format select; "Export…" opens the system save dialog; the write shows on the files feature's progress card with Cancel. | No modal, the export sits where the list is, and every write shares one progress card. |
| Rows pre-checked: the first | The row the panel shows, or every row with annotations when it shows all rows. | The list the user looks at is what they mean to export. |
| "No data to export" message box | The button is disabled, its accessible name says why ("No data to export", "The decoder is still decoding"). | No modal for a state the button can show. |
| Default name `decoder--yyMMdd-hhmmss` (PXTOOL's double dash) | `decoder-yyMMdd-hhmmss` | PXTOOL's double dash is a slip. |

## Parity (docs/parity-matrix.md row 77)

| PXTOOL function | Status | Note |
| --- | --- | --- |
| Protocol list export to CSV or TXT (row 77) | Done | `Session.exportProtocol`, written in Rust (`ext/pxstudio-core/src/protocol_export.rs`), the same header `Id,Time[ns],<rows>`, merge by start sample and time with 2 decimals as PXTOOL's `save_proc`. |
| CSV escaping | Changed on purpose | PXTOOL writes cells unquoted, so a comma in an annotation breaks the columns; cells with a comma, quote or line break are now quoted. |
| Cancel | Done | `Session.cancelTransfer`; the `.part` file is removed. |
| Remembered folder | Done | Its own key (`protocol`) in the files feature's remembered folders. |

## Open points

- Headless tests cannot read the disk (no `fs` grant): the UI test checks the save dialog's title, name and filter and the "Exported" toast; the file's content is checked by `ext/pxstudio-core/tests/protocol_export.rs`.
- The disabled Export button (no annotations, still decoding) has no headless test of its own.

## Requests for the orchestrator

- A menu entry "Export Protocol List…" (File menu) and a shortcut, if wanted (`menu.ts`, `commands.ts` belong to p5-wave-ux).
