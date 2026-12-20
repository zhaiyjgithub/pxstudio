# Trigger: notes (core gaps, item 4)

## Motion inventory

None. A file's trigger fills the existing form in place; the lock message text changes, nothing animates.

## Redesigns

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| `session.trigger` written by `TriggerDock::get_session`: an object shaped like the dock's widgets (`advTriggerMode`, `triggerPos`, `stageTriggerValue0<i>`, `serialTrigger*`) | The core writes its own `pxstudioTrigger` object under the same `session` entry: `{version: 1, logic: {enabled, position, mode, simple, stages[], serialStart, serialStop, serialClock, serialData, serialChannel, serialBits}}` or `{version: 1, dso: {position, source, slope, channel, margin, holdoff}}`, for the current work mode only | One shape (`LogicTriggerRaw` / `DsoTriggerRaw`) for the bridge, the model and the file. A different key means PXTOOL never misreads it, and PXStudio ignores PXTOOL's object. |
| A file's trigger panel said "A file has no trigger." | "The trigger saved with this file, read-only." | A file now carries a trigger; the form shows it locked. |

## Parity

| PXTOOL function | Status | Note |
| --- | --- | --- |
| Trigger settings saved with the file (`gen_config_json`) | done | `genSessionData` writes `pxstudioTrigger` (logic or DSO of the current mode). A file opened without a trigger writes none. A file opened with one writes it back. |
| Trigger settings restored on open (`set_session`) | done | `open_file` reads the `session` entry and fills the bridge's copy. The same checks as `apply_logic_trigger` (position, symbols `01XRFC`, 1 to 16 stages, serial 1 to 16 bits); an invalid or missing object keeps the defaults without an error. Nothing is armed (a file has no trigger hardware). |
| Reading a PXTOOL-written trigger | not done | PXTOOL's object is a different shape; a `.dsl` from PXTOOL opens with default trigger. |
| Opening a device after a file | done | A file-loaded trigger is dropped; the device's trigger starts at the defaults again. |

## Open points

- DSO restore is covered by the code path, not by a test: the demo's DSO mode has no saved file in the tests. For a DSO file `Session.trigger()` still reads the values the device reports where it reports them, so those win over the saved ones.
- PXTOOL files do not carry `pxstudioTrigger`, so they show the defaults.
- Hardware: none needed.

## Requests for the orchestrator

- DESIGN.md Trigger parity row: "Trigger settings saved/restored" done, with the redesign row above (own JSON key). Remove the matching open point.
