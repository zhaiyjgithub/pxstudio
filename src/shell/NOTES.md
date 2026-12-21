# Notes: src/shell

## Motion inventory (P5 shell gaps)

| Screen | Motion | Source |
| --- | --- | --- |
| Help menu | The menu's own open and close; no custom motion | nsh menu |
| "Save captured data?" on quit and on device switch | Enter and exit of the alert dialog: the `AlertDialog` fade and scale from `src/ui`, no custom curve | `src/ui` AlertDialog |
| Command-line open | None (it reuses the Open flow and its dialogs) | |

## Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Help menu: Manual, Report Issue, Update, Log Options, About, each its own action | One Help menu with Manual, Report a Bug, Check for Updates, Log, About | Same destinations; Log shows the Log tab of the bottom dock instead of opening a log file |

## Parity rows

(Numbers are rows of `docs/parity-matrix.md`.)

| Row | PXTOOL | State |
| --- | --- | --- |
| 136 | Help > Manual | Built: `app.manual` opens the vendor download page, where the user guide is |
| 145 | Help > Report issue, Update, Log options | Built: `app.bugReport`, `app.update`, `app.logOptions` |

## Open points

- PXTOOL opens a local `ug.pdf` for the manual. PXStudio ships none, so Manual opens the vendor download page (`help.manualUrl`; the .cn page in zh-CN). Replace the address when a manual is published.
- PXTOOL's Log Options opens the log file; PXStudio shows the Log panel.
