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
| 101 | Save captured data? on quit | Built: `QuitGuard` (src/features/capture) answers `Application.on("quitRequest")`; Save opens the Save dialog and quits after the write, Don't Save quits, Cancel calls the quit off. Also asked for system quit requests (logout, shutdown) on macOS and Windows |
| 19 | Save captured data? on device switch | Partly built: `guardOf(core).requestDeviceSwitch(id)` asks and then opens the device. The only call site, the title bar's device menu (`TitleBar.tsx:46`, `core.openDevice`), is outside the boundaries and still switches without asking. See requests |
| 139 | Open a file named on the command line | Built: `listenForLaunch` (src/shell/launch.ts) opens the first non-option argument of `Application.launch()` and of each `secondInstance`, relative to its `cwd`, through `filesOf(core).requestOpen` (so the "Save captured data?" question and the `.dsl` check apply) |
| 91 | Drop a file on the window | Not built: NSH 0.10 has no window drop event (`drop` appears only in `test.d.ts`) |
| 100 | Screenshot | Not built: NSH 0.10 has no window capture API (no `capture` or `screenshot` in `desktop.d.ts` or `index.d.ts`); the test harness's `screenshot` is headless only |

## Open points

- PXTOOL opens a local `ug.pdf` for the manual. PXStudio ships none, so Manual opens the vendor download page (`help.manualUrl`; the .cn page in zh-CN). Replace the address when a manual is published.
- PXTOOL's Log Options opens the log file; PXStudio shows the Log panel.
- The quit question has no host in the shell yet: `<QuitGuard core>` is mounted inside the waveform panel's render in `panels.tsx` so it has the core. It is a dialog (portal), so it does not take layout.
- Row 139 is tested for the argument rule and the wiring with a stand-in `Application`; the headless harness cannot send a `secondInstance` event. A later launch only reaches the app on Windows and Linux with `"singleInstance": true` in `nsh.json`, which is not set.

## Requests (files outside this step's boundaries)

- `src/shell/Shell.tsx`: render `<QuitGuard core={core} />` next to `<FilesHost core={core} />` in `Shell`, then drop the `QuitGuard` wrapper in `panels.tsx` (waveform spec back to `<WaveformPanel core={core} />`).
- `src/shell/TitleBar.tsx:46`: change `onSelect={() => core.openDevice(d().id)}` to `onSelect={() => guardOf(core).requestDeviceSwitch(d().id)}` (import `guardOf` from `src/features/capture/guard`). This completes row 19.
- `nsh.json` (not editable here): add `"singleInstance": true` so a second launch on Windows and Linux hands its file to the running app (row 139). Without it a second launch starts a second app.
- Row 47: `view.zoomRegion` ("Zoom to Selection") sits in the View menu after Zoom to Fit, with no key. Test in `Shell.test.tsx`.
- Row 67 (remove all decoders): a trash button in the Decoders panel header (`DecodersPanel.tsx`) opens a confirmation (AlertDialog) and removes every decoder with `removeDecoder`. Its test is `RemoveDecoders.test.tsx` here, since `src/features/decoder/**` test files are not edited in this step.
