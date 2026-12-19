# Files: open, save, export

Branch `p5-files`. Written before the UI code; update it with the code.

PXTOOL reference (DSView repo, `PXTOOL/pv/`): `toolbars/filebar.cpp` (the File menu), `mainwindow.cpp`
(`on_load_file`, `on_save`, `on_export`, `on_export_format`, `on_import_*`, `confirm_to_store_data`,
`on_screenShot`), `storesession.cpp` (`save_start`, `MakeExportFile`), `dialogs/storeprogress.cpp`
(save/export dialog and progress).

## What NSH 0.10 gives (looked up in `.nsh/types` and the 0.10.0 crates)

- `pickSavePath` (`nsh/desktop`): a native save dialog that returns an absolute path (filters, suggested
  name, start folder, button label). It is the only dialog that returns a path.
- `Picker.pickFiles` (`nsh`): a native open dialog that returns the file's **bytes**, not its path. The
  core opens a file by path (`App.openFile(path)`), so the picker cannot feed it. Staging the bytes would go
  through `fs/promises.writeFile`, which caps at 8 MiB, into a folder the app has no API to name (no temp
  dir). Not done; see "Requests" 1.
- `Application.on("openFiles")`: files the system opens the app with (Finder "Open With", a double click
  on an associated file, a drop on the Dock icon), with absolute paths. Used.
- `fs/promises.exists` checks a destination before a write. Used; a path it may not read counts as "not there"
  and the core replaces the file.
- `nsh.json` has no `capabilities` key, so every API is open. If the orchestrator adds `capabilities`, the
  files feature needs `fs` (read and write on the user's folders) and nothing else (`pickSavePath` needs
  `picker` according to its doc comment; add `"picker": true`). No change to `nsh.json` is made here.

## Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| File button with a three-level menu (Config, Import, Export, Capture) | A File menu in the application menu with Open, Open Recent, Save Data and Export Data, each with a shortcut | A two-level menu hides the common actions. Open/Save/Export are one click or one key from the menu or the keyboard. |
| "Import DSL Data" (open a `.dsl`) and "Export DSL Data" (save a `.dsl`) | Named Open and Save Data | The names say what the user does; "import" and "export" of the same format confused the two directions. |
| Native file dialog first, then a progress dialog that doubles as the export options form (format radio buttons, cursor range, original/compressed) | One Export dialog: format select, destination path with a Browse button (native save dialog), Export button. Progress is a floating card, not a modal | Format choice no longer lives in the dialog's file filter list or mixes with history. Work continues in the window while a file is written. |
| Progress dialog that closes by itself on a timer, errors in a modal MsgBox | Progress card with a bar; a toast says Saved or the error, the card keeps the error until dismissed | Errors and completion are non-blocking and stay readable. |
| Open: native dialog only | Open dialog: a path field and the five recent files; File > Open Recent; the system's "open with" | NSH has no open dialog that returns a path (see above). Recent files are new: PXTOOL keeps only the last folder. |
| "Save captured data?" message box on the first open after a hardware capture | An alert dialog with Save, Don't Save and Cancel | Same behaviour, with the three outcomes named in the buttons (PXTOOL's box had Yes/No only, and No lost the data without saying so). |
| Save and Save As both open the same dialog (`sc_save`, `sc_save_as`) | One Save Data command | Two commands with one behaviour. |
| Save and export stop a running capture first | Save and Export are disabled while a capture runs | Stopping a capture by saving it is a side effect the user did not ask for; Stop is one click away. Needs no core change. |

## Motion inventory

| Surface | Motion | Token |
| --- | --- | --- |
| Open, Save and Export dialogs, Save-captured-data alert | nsh-shadcn Dialog/AlertDialog open and close (fade and scale) as shipped | nsh-shadcn Dialog/AlertDialog defaults (not changed here) |
| Progress card | Appears and leaves without a transition (an `If`; NSH 0.10 has no exit animation for it); the bar fills with the value as nsh-shadcn Progress draws it | none; Progress's own |
| Format select, buttons | the ui layer's own press and wash | `motionClass.press`, `motionClass.wash` |
| Toasts (saved, opened, errors) | nsh-shadcn Toaster | library default |

## Parity table

| PXTOOL function | PXStudio status | Note |
| --- | --- | --- |
| File > Import > Import DSL Data (open `.dsl`) | done, redesigned | Open dialog and `App.openFile`; the file opens as a device. Decoders are restored by the core; `loadResults` is read and a toast names decoders that did not restore. |
| Open dialog filter `*.dsl`, remembered folder | redesigned | Path field plus recent files; no native browse (needs core, request 1). |
| Open from the command line, double click, Finder "Open With" | done (system open) | `Application.on("openFiles")`. A file association needs a bundle setting in `nsh.json` (request 3). Command-line arguments of a first launch are not read. |
| "Save captured data?" before opening a file after a hardware capture | done | Tracked in the UI: a capture started from the commands, or new data from elsewhere, until a save or an open. Asked only for hardware data, as PXTOOL. |
| File > Export > Export DSL Data (save session) | done, redesigned | Save Data: native save dialog or typed path, `Session.save` with progress. Name: `<device>-<yymmdd-hhmmss>.dsl`. |
| Save As (Ctrl+Shift+S) | redesigned | Same command as Save; there is no existing "current file" to overwrite. |
| File > Export > Export Other Formats, per-format menu items | done, redesigned | Export dialog with a format select (formats the open device's work mode can write, from `App.exportFormats`), `Session.export`. |
| Export default name `<device>-<mode>-<time>.<ext>`, last folder, last format | done | Name uses the work mode's short name; the last folder and last format are kept in `Storage`. Default format CSV. |
| Overwrite confirmation | done | The native dialog confirms in Browse; a typed existing path asks for a second press ("Replace"). |
| Save captured data before a capture starts or the app quits | not done | PXTOOL asks on quit and device switch too; only the open is covered here (quit needs `Application.on("quitRequest")` in the shell). |
| Store progress dialog with percent and error message | redesigned | Progress card (bar and percent), error in the card and a toast. |
| Error messages: no data, no file name, write failure | done | The core's error text is shown; empty data disables Save and Export. |
| Export range from cursor A to cursor B | needs core | `ExportOptions` has `path` and `format` only. |
| Export "Original data" / "Compressed data" (CSV) | needs core | No option in `ExportOptions`. |
| Per-format export options (`InputOutputOptionsDlg`, `sr_output_options_get`) | needs core | The bridge does not list a format's options or take them. |
| Cancel a running save or export | needs core | `Session.save`/`export` return a promise and a progress callback only. |
| File > Import > Import Other Formats (CSV and other `sr_input` modules) | needs core | No import API: `App.openFile` takes `.dsl` only. |
| File > Config > Load / Store / Default session (`.dsc`) | needs core | The bridge has `loadDecoders(json)` only; device and view settings are not a session file. |
| File > Capture (screenshot to png/jpeg) | not done | No window capture in the NSH 0.10 API (`.nsh/types`). |
| Mixed-signal (MSO) save, "multiple data types" error | needs core | The core decides; its error is shown. Not tested here. |
| Open a file in a new tab (`MainWindow::on_load_file` creates a session tab) | not done | The bridge has one session per app; opening replaces the current device. |
| Open dir / session dir / export dir / export format history (`userHistory`) | done | `Storage` keys `pxstudio.files.*.v1`. Session dir is unused (no `.dsc`). |
| Drag a file onto the window | not done | No window drop event in `.nsh/types`. |

## Requests for the orchestrator

1. **A native Open dialog that returns a path.** `Picker.pickFiles` returns bytes. The Rust core
   (`ext/pxstudio-core`) can show one with `nsh_core::file_dialog::OpenDialog` or the platform's own; expose
   `App.pickOpenPath(filters)`. When it exists, the Open dialog gets a Browse button (the path logic in
   `names.ts` and `files.ts` is already independent of how the path is found).
2. **Shell.tsx:** mount the host once, as the last child of the shell's root `View` (it needs a positioned
   parent for the progress card):

   ```tsx
   import { FilesHost } from "../features/files/FilesHost";
   // ... inside Shell(), after <Toaster />
   <FilesHost core={core} />
   ```

   `createCommands` and the menu already create the controller (`filesOf(core)`), so no other change.
   **Without that line the File menu's Open, Save Data and Export Data open dialogs nobody draws**: on this
   branch alone the commands are wired but invisible in the app (the feature's fixture mounts the host and
   its tests use it). Recent files from the menu and the system's open work without it (toasts only).
3. **Toolbar group** (optional): `file.open`, `file.save`, `file.export` are in `commands`; a "File" group in
   the Shell toolbar is `["file.open","file.save","file.export"].map((id) => toolbarAction(commands[id]))`.
4. **nsh.json** (optional): a file association for `.dsl`, so the system's open works from Finder.

## Tests and what they leave out

- `names.test.tsx`: the path, name, format and recent-file rules (pure).
- `Files.test.tsx` on `testing/Fixture.tsx` (the real core, commands, menu and host, plus the three file
  buttons and an Instant Capture button): Open (field, recent list, errors inline, Escape/Cancel), the
  shortcuts Mod+O/Mod+S/Mod+E through the application menu, Save to `.dsl` and reopen it, the `.dsl` suffix,
  Export with the format select and the extension following it, Replace on an existing file, Browse with the
  native save dialog stood in by `open`'s `modules` (`nsh/desktop.pickSavePath`) and its title, button,
  name, folder and filters checked, cancel, a failing write in the progress card and Dismiss, the empty
  path, and "Save captured data?" with Cancel, Don't Save and Save….
- Headless tests cannot read the disk: an app without `capabilities` is refused `fs` in `nsh test`
  ("filesystem read … is not granted by capabilities.fs.read"). So the tests check a save by opening the
  file again and an export by the core's success; the export's content is covered by
  `ext/pxstudio-core/tests/chain.rs`. `exists` is stood in by Storage `fake.exists` in the fixture.
- Not driven: the real native save dialog, the system's `openFiles` event, the progress bar mid-write (the
  demo's writes finish within one frame), the success card's 4 s self-clear.
- The demo device is not hardware, so the fixture asks "Save captured data?" for it (`promptFor`); the app
  asks only for hardware, as PXTOOL.
- Runtime debug warnings: tests that show a toast log one "a signal was written in a component body" (and
  the reopen one "… in an effect") without a target; tests without a toast log none, so they come from the
  nsh-shadcn Toaster, not from this feature's code. Not fixed here.

## Full test run (accepted with a caveat)

`nsh test` in this worktree: 112 tests, 103 passed, 8 failed, 1 skipped. Every failure is in
`src/features/decoder/Decoder.test.tsx` (empty decoder list, "Decoder not found: uart_c"). The same file fails
9 of 9 on the unmodified base 5f2cd3b in this worktree (checked with the changes stashed). The cause is believed
to be the shared pxstudio-core cargo target missing `c_decoders` while the parallel p5-trigger-search workflow
rebuilds the core. The orchestrator reruns the full suite on `nsh-build` after merging. `Shell.tsx` is left
untouched here; the orchestrator adds the line from request 2 at merge.

## Open points

- Open has no Browse button until request 1; typing a path is the only way in the Open dialog.
- The File toolbar group (request 3) is the orchestrator's call.
- A first look in a real window, light and dark, is still to do (`nsh run`).

## Not done

See the parity table rows marked "needs core" or "not done".
