# Log: notes
## Log options (FEAT-003 item 4, parity row 133)
### Decision: Log panel, not Settings
The options sit in a popover on the Log panel's toolbar ("Log options"). They act on the log the
panel shows (what is written, where the file is, clearing and opening it), and PXTOOL keeps them
in its log bar (`logobar.cpp`). Settings keeps no copy: one place, and the user finds them where
the log is. The Help-menu command `app.logOptions` ("Log") shows the panel.
### Motion inventory
Only the popover's open and close (the nsh-shadcn Popover default). The file size is a number and
is not animated (tabular numerals). The Select and the checkboxes change at once.
### Behaviour
- Level 0 to 5 (none, error, warning, info, debug, detail) is the core's xlog level: what the core
  records. It applies to the log file; the panel's own filter (error, warning, info) keeps filtering
  the messages the core sends the app.
- "Save log to file" attaches the file receiver (`dsv_log_enalbe_logfile`); off detaches it and keeps
  the file. "Add to the existing file" is PXTOOL's append mode and applies when saving starts (off
  starts the file empty). Changing it while saving takes effect the next time saving starts.
- "Clear file" empties the file while it is written (`dsv_clear_log_file` resets it) and deletes it
  otherwise. "Open file" opens it with the system's program (`open`, `explorer`, `xdg-open`), from
  Rust: nsh's `openUrl` refuses `file:` URLs. Both are disabled until the file exists.
- The panel's own Clear still empties the panel's list only.
- The settings are kept in Storage (`pxstudio.log.file.v1`) and applied again when the log starts;
  the core keeps no state across runs. Bad saved data is ignored.
- The core had no log context in PXStudio (`dsv_log` was never made, so nothing was logged). The
  bridge now makes it at startup without the console receiver (the app has no console), so the file
  is the only place it writes.
- File path: PXTOOL's (`<app data>/PXTOOL.log`). `PXSTUDIO_LOG_FILE` overrides it (the tests use it).
### PXTOOL UI | Redesign | Reason
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| A log bar with a level combo, save and append check boxes and Open and Clear buttons | One "Log options" popover on the panel's toolbar, the controls named, the file's path and size shown | The bar is a second strip; the options belong with the panel and the file's state is useful beside them |
| Level combo: 0 to 5 as numbers | Named levels (None, Error, Warning, Info, Debug, Detail) | Numbers say nothing |
### Parity
| Row | State |
| --- | --- |
| 133 Log options: level 0-5, save to file, append, open, clear | Done: popover on the Log panel; level, save, append, open, clear. Open launches a program, so it is covered by the disabled and enabled state only |
### Open points
- The panel lists the messages the core sends the app (error, warning, info). Debug and detail lines
  go to the file only; showing them in the panel needs the core to deliver them (`dsv_take_ui_logs`
  is not drained by the bridge). Not done.
- `xlog_remove_receiver_by_index` does not close the file it detaches; the handle stays open until
  exit. Harmless; it is in `core/common/log/xlog.c`.
### Tests
- `ext/pxstudio-core/tests/log.rs`: real file in a temp folder (defaults, bad levels, write, level,
  append against empty, clear while written and not).
- `core/pxcore/test/test_log.cpp`: the same on pv/log.cpp (ctest `pxcore_unit`).
- `Log.test.tsx`: the popover shows the core's state, saving creates the file and a level change
  grows it, Clear file empties it, settings are saved and applied at startup, bad saved data, Chinese.
### Needs hardware
None. Pressing Open file launches the system's program; not pressed in tests.
