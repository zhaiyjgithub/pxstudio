# Files: session configuration (`.dsc`)
Load, Store and Default for the active session (parity row 99, PXTOOL
`gen_config_json`, `load_config_from_json`, `FileBar` Load / Store / Default).
The core does the work (`Session.storeConfig`, `loadConfig`, `defaultConfig`);
`files.ts` owns the dialogs and the toasts.

## Motion inventory
| Element | Trigger | Motion | Token | Reduced motion |
| --- | --- | --- | --- | --- |
| "Reset to defaults?" alert | `files.defaultConfig()` | the AlertDialog's own enter and exit (fade and scale of the overlay and content) | the library's dialog motion | appears at once |
| Result toast (stored, loaded, defaults, errors) | the action ends | the Toaster's slide-in and fade | the library's toast motion | appears at once |
Load and Store use the system dialogs, so they add no panel of their own.

## Redesign
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Load, Store, Default in the File button's "Session" submenu, no result shown | The same three actions as commands (requests below); a toast says what was applied and lists what was skipped, with the reason | PXTOOL shows nothing when a part of a file does not fit (a wrong device is a dialog, the rest is silent) |
| Default loads `<driver><mode>.def.dsc` from the firmware folder and does nothing for a device without one | Same file when there is one; otherwise decoders go, channels come back on under their index, the logic trigger is the default | The demo device has no shipped profile, so Default would never do anything on it |
| Default runs at once | Default asks "Reset to defaults?" first | It removes decoders and renames channels; PXTOOL's decoders went without a question as well, but the action is a menu entry next to Load |
| Store suggests `<driver><mode>.ses.dsc` in the profile folder | Store suggests `<driver><mode>.dsc` in the folder the last session file used (`pxstudio.files.dirs.v1`, key `session`) | PXTOOL's `ses` names are the automatic per-device profile; user files get the plain name |

## Parity
| Row | What | State here |
| --- | --- | --- |
| 99 | Session config `.dsc` Load / Store / Default | done in the core and in `files.ts`; commands and menu entries are requests below |

## Decisions
- **Format.** The keys are PXTOOL's `gen_config_json`: `Version` 3, `Device` (the driver name), `DeviceMode`, `Title`, `CollectMode` (hardware logic), the `SR_CONF_DEVICE_SESSIONS` values by their `info->name`, `channel` (index, type, enabled, name, colour, view_index, and vdiv, vfactor, coupling, zeroPos for oscilloscope and analog channels), `decoder`. The trigger is our own `pxstudioTrigger` object (DESIGN.md "Trigger in session files"); PXTOOL's `trigger` object is not read, and a file that has only that reports the trigger as skipped. The same function writes the `session` entry of a `.dsl` file (it carries `decoder` and `channel` now; the old `Channels` key had no reader).
- **Channels come from the device, not the signal list.** A disabled channel has no signal, so PXTOOL wrote only enabled channels and switched off every channel a file did not list. A file written here lists every channel; a PXTOOL file's missing channels still go off.
- **Not read from PXTOOL files:** measure, `strigger`, analog mapping and analog-to-logic keys, `row_height`, `Language`. Not written: the same.
- **Checks.** `Version` below 2 or missing and a file that is not JSON or not an object: `invalidRequest`. A file that does not exist or cannot be opened: `loadFailed`. Another driver or another mode: `invalidState` (PXTOOL checked this for hardware only; here for every device, because a mode mismatch would otherwise switch every channel off). A capture or a save running: `captureInProgress` / `sessionBusy`. Nothing changes before these pass. After them, a part that does not fit is skipped and reported: a channel the device does not have, an option the driver refuses, a trigger the device cannot run, decoders in a non-logic mode.
- **Order.** Decoders already on the session go first (PXTOOL's `del_all_protocol`), then collect mode (hardware logic), device options (the demo's pattern first, because it rebuilds the channels), channels (on/off first: switching a channel rebuilds the traces and drops their colours), trigger, decoders. A decoder needs data; switching channels drops the captured data, so the restored decoders decode the next capture.
- **Default without a shipped profile** does not reset device options (nothing says what their defaults are). The confirmation text promises decoders, channels and trigger only.
- **Files as devices.** A file's options and trigger cannot change; those parts are skipped with the reason.

## Open points
- Device options for devices without a default profile (the demo): a reset would need the driver's defaults, which libsigrok does not list.
- Hardware (`DSLogic`, `DSCope`) was not available: the collect mode, a shipped `.def.dsc` and an oscilloscope round trip are written after PXTOOL's code but not run on a device.
- The automatic per-device profile PXTOOL saves on exit and loads on open (`gen_config_file_path`, `load_device_config`) is not part of this step.

## Requests (commands and menu, `src/shell/commands.ts`, `menu.ts`)
| id | label key | shortcut | calls |
| --- | --- | --- | --- |
| `config.load` | `files.loadConfig` (new key "Load Session Configuration…", "加载会话配置…") | none | `filesOf(core).loadConfig()`; enabled by `files.canConfig()` |
| `config.store` | `files.storeConfig` (new key "Store Session Configuration…", "保存会话配置…") | none | `filesOf(core).storeConfig()`; enabled by `files.canConfig()` |
| `config.default` | `files.defaultConfig` (new key "Default Session Configuration…", "恢复默认会话配置…") | none | `filesOf(core).defaultConfig()`; enabled by `files.canConfig()` |
Menu: File, a "Session Configuration" group after Export Data… with the three entries. The label keys are not added yet: the command table is not in this step's scope (the fixture's buttons carry plain English labels).
