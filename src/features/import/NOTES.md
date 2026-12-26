# Import other formats: notes for DESIGN.md and the parity matrix

PXTOOL reference: `pv/mainwindow.cpp` (`on_import_format_triggered` l.1997, `on_import_file` l.1463),
`pv/toolbars/filebar.cpp` (File > Import menu), `pv/data/inputimporter.cpp`, `pv/data/formatcapability.cpp`
(`resolveImportFormatSelection`), `pv/dialogs/inputoutputoptioneditor.cpp` (options dialog).

## What was built

- `src/features/import/formats.ts`: the 13 format ids in the core's order (`binary`, `chronovu-la8`, `csv`,
  `isf`, `logicport`, `null`, `protocoldata`, `raw_analog`, `saleae`, `stf`, `trace32_ad`, `vcd`, `wav`),
  their names (`import.format.<id>`), the picker filters, `resolveImportFormat` (PXTOOL's order: the id, then
  the file's extension) and the failure texts (`import:<reason>` from the core to `import.reason.<reason>`).
- `src/features/import/import.ts`: `importOf(core, files)`. `begin(formatId?)` opens the native open dialog
  (`pickOpenPath`) in the Open folder with the format's filters (Import Other Formats: all supported files, then
  one filter per format), resolves the format, calls `App.importPlan` (DSView CSV detection), then shows the
  options step when the format has options, or imports at once. `submit()` calls `App.importFile`; a success
  toasts `Imported <name>` and the core has made and activated the new tab (named after the file's base name).
  A failure keeps the dialog up with the translated reason; no tab is made.
- `src/features/import/ImportDialog.tsx`, mounted by `src/features/files/FilesHost.tsx`. It reuses the Export
  dialog's `OptionField` (now exported from `ExportOptionsFields.tsx`, with `values`/`onChange` props instead
  of the files controller).
- `Files` gained `openDir()` and `rememberOpenDir(path)`: Open and Import share one folder, as
  `userHistory.openDir` does in PXTOOL.
- Commands `file.import` (Import Other Formats…) and `file.import.<id>` (13), enabled with `files.canOpen`;
  File > Import submenu after Open Recent. The per-format commands, like the recent-file slots, cannot be given
  keys in Settings (`isBindable`).

## Parity table

| PXTOOL function | State | Note |
| --- | --- | --- |
| File > Import > Import DSL Data | done | Open… (existing); not repeated in the Import submenu |
| Import Other Formats… (one dialog, format by filter or extension) | redesigned | One native picker with "All supported files" first and a filter per format; the format comes from the file's extension (`resolveImportFormat`). NSH's `pickOpenPath` does not report the chosen filter, so the filter step of `resolveImportFormatSelection` is not used; the per-format items cover it |
| 13 per-format menu items ("Import <desc>…") | done | File > Import, names translated |
| Native file dialog filtered by the module's extensions, any file when it has none | done | `formatFilters`; binary and null pick any file |
| "Unsupported import format." when no format matches | done | Toast `import.unsupported`, before the core reads anything |
| Remember the last folder (shared with Open) | done | `Files.openDir` / `rememberOpenDir` |
| DSView CSV export detected and switched to csv with preset options | done | `App.importPlan`; the options step says so (`import.detectedCsv`) |
| Per-format options dialog (combo, checkbox, spin box, strict 64-bit text) | redesigned | Options step of the Import dialog, kinds as in PXTOOL; long option lists scroll |
| Invalid number → "Invalid Option" warning, dialog stays | redesigned | Inline field error under the field and Import disabled until it is fixed |
| Cancel in the options dialog aborts silently | done | |
| Opens in a new session tab, named after the file, activated | done | `App.importFile` (core) |
| Two-pass import, csv sample rate/limit applied | done | core `InputImporter` + bridge (FEAT-001) |
| Failure "Failed to import "<file>" as <format>.\n<reason>", nothing created | redesigned | The dialog shows the translated reason inline and stays, so the options can be changed and Import pressed again; no tab is made |
| Import progress | not done | PXTOOL has none (modal block); the dialog shows a spinner and "Importing…" while the core reads |
| Option names and descriptions | as PXTOOL | The core's English names from the libsigrok modules, as PXTOOL shows them and as the Export dialog does for options it has no translation for |

## Redesigns and reasons

- **Options step after the native picker, not a second modal.** PXTOOL opens a file dialog, then a separate
  options dialog. Here the native picker is still first (it is the only way to get a path), and the options
  appear in one app dialog that also carries the failure reason. The user fixes an option and presses Import
  again instead of starting over from the menu.
- **Inline errors instead of message boxes.** "Invalid Option" and "Failed to import" were modal message boxes.
  A bad number now shows under its field and disables Import; a failed import shows its reason in the dialog.
  Unsupported format is a toast, because no dialog is up yet at that point.
- **Formats without options import at once.** The dialog appears for them only if the import fails, so isf and
  wav behave like PXTOOL (no options dialog) and the failure still has a place to be read.
- **No Import DSL Data item.** Open… already opens `.dsl` (DESIGN.md renamed it); the submenu holds only the
  other formats.

## Motion inventory: Import dialog

| Change | Motion | Reduced motion |
| --- | --- | --- |
| Import dialog opens (options step) and closes (Import succeeded, Cancel, Escape) | nsh-shadcn Dialog open and close (fade and scale) as shipped | nsh-shadcn Dialog default |
| Dialog appears for a format without options after a failure | same Dialog open | same |
| DSView CSV note, failure reason, field error appear | appear and leave without a transition (`If`) | none |
| Options list scrolls | ScrollArea scrolling, no animation added | none |
| Busy: spinner and "Importing…" in the footer | nsh-shadcn Spinner rotation | Spinner's own |
| File > Import submenu | system menu (macOS) or `AppMenuBar` popups as shipped | as shipped |
| Toasts (imported, unsupported) | nsh-shadcn Toaster | library default |

There is no step change animation: the native picker is the first step and the dialog the second.

## Requests for shared files (not edited here)

1. `DESIGN.md`, section "Files: open, save, export (P5, step 5)": add after "### Parity with PXTOOL" a section
   "### Import other formats" with the "What was built" list, the redesigns and the motion inventory above,
   and in its File menu sentence add "Import (Import Other Formats… and one item per format)" after Open Recent.
   In the Files parity table, change the row "File > Import > Import DSL Data" note to add: "The other formats
   are under File > Import (see Import other formats)."
2. `docs/parity-matrix.md` row 98: append
   `| **Update:** done (import formats): File > Import submenu with Import Other Formats… and the 13 libsigrok input formats; options step, DSView CSV detection, new session tab, translated failure reasons (`App.importFormats`, `App.importPlan`, `App.importFile`).`
3. `nsh.json`, `App.tsx`: nothing needed.
