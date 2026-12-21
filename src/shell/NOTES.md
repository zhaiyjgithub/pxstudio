# Shell: notes

## Motion inventory: zoom hints in oscilloscope mode

| Element | Motion |
| --- | --- |
| Zoom menu items and toolbar hints | None. The text changes with the mode; the hint uses the existing tooltip enter and exit. |

## Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Zoom buttons act on a "time base" knob in oscilloscope mode, with the same names as in logic mode | In oscilloscope mode the View menu items and the toolbar hints read `Zoom In: shorter time per division`, `Zoom Out: longer time per division` and `Zoom to Fit: fits 10 divisions at the current time per division` | The command does something else there (parity B1), so its name says so. |

## Behaviour

- `Command.hint` is set by the command from the work mode. `describe(command)` joins it to the label for the menu; the toolbar passes it as the tooltip text.
- The toolbar button's accessible name and the Settings > Keyboard name stay `Zoom In`, `Zoom Out`, `Zoom to Fit` in both modes, so a shortcut keeps one name.
- Zoom to Fit does not change the time per division: it shows the ten divisions at the current one (`ext/pxstudio-core/tests/dso.rs`). Its hint says that, not that it changes the time per division.

## Open points

- The task text asked for Fit to say it changes the time per division. The core's fit keeps it, so the hint states what fit does.
## i18n
- Command labels are the texts `command.<id>` (a getter on `Command.label`, set after the definitions in `createCommands`), panel titles are `panel.<id>` (a getter on `PanelSpec.title`), so the menu, the toolbar, the activity bar and the dock tabs follow the language when it changes. The application menu is rebuilt by its effect because `t` is read in it. Details: `src/i18n/NOTES.md`.
