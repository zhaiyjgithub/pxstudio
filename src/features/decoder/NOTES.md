# Decoder: notes

## Motion inventory: Export Protocol List… from the File menu

| Element | Motion |
| --- | --- |
| Lists dock | If it is closed it opens as it does for the Lists command; no motion of its own. |
| Export popover | The existing Popover enter and exit; it opens as the dock shows. |

## Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Protocol list export is a button of the protocol dock only | The same export is also File > Export Protocol List…, which shows the Protocol panel and opens the export popover; the panel's Export button stays | Every export is found under File, next to Export Data. |

## Parity

| Row | Status |
| --- | --- |
| Post-processing and export options: File menu item for the protocol list export | done: command `file.exportProtocol`, `exportRequest.ts` |

## Behaviour

- The command is off when no decoder is listed, the listed decoder is still decoding, has no annotations, or a file is being written. These are the conditions that disable the panel's button.
- It acts on the decoder the Protocol panel lists, with the rows the popover starts with.
- It has no default shortcut. Settings > Keyboard lists it, so the user can bind one.

## Open points

- None.
