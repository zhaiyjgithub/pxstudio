# Log: redesign notes (for the orchestrator to merge into DESIGN.md)

Phase 1 of the MCP and structured logging work (spec `.kiro/specs/pxstudio-mcp`, R1, R2).

## Redesigns

- **No "Add to the existing file".** Every start of the app writes a new
  `logs/<start time>.jsonl`, so there is nothing to append to. PXTOOL's option
  (`logobar.cpp`) is gone from the options popover and from `LogSettings`. A
  saved `pxstudio.log.file.v1` that has `append` is still read; the field is
  ignored (`parseFileSettings`).
- **Save to file is on by default** (level info). PXTOOL's default was off.
  A user who changed any log option before this change has `saveToFile: false`
  saved (the first version saved all three fields); that value is kept, so
  they keep what they had until they turn it on.
- **"Open file" is "Open log folder".** The log is one file per start and the
  useful action is to see all of them (and the newest 20 kept, 100 MB at
  most), so the button opens `logs/` in Finder / Explorer.
- **"Clear file" empties this start's file** (and writes its first line again)
  instead of deleting it when saving is off: the file always exists now.
- The popover shows the path of this start's file and its size, as before.

## Motion inventory

No new motion: the popover and its controls are unchanged apart from one
checkbox and its help text removed.

## Requests for shared files (orchestrator)

- `DESIGN.md`: add the redesign list above (no append, default on, open
  folder, clear).
- `docs/parity-matrix.md` row 133 ("Log options: level 0–5, save to file,
  append, open, clear"): append is removed and "open" opens the folder; see
  above.
- `src/i18n/en.ts` and `zh-CN.ts` were edited in this branch (they cannot be
  done without): removed `log.append`, `log.appendHelp`; `log.openFile` is now
  "Open log folder" / "打开日志文件夹". Only those three lines; keep them when
  merging.

## Findings on the "to verify" items of design §11

- **xlog locking**: `xlog_err` and the others call every receiver with the
  context's (non-recursive) mutex held. The new receiver only calls Rust's
  `log::core_line`, which takes two short mutexes (the memory buffer and the
  writer's queue; neither is held during I/O) and never logs back into xlog.
- **One context, not two**: `SigSession::init()` calls
  `ds_log_set_context(dsv_log_context())`, so libsigrok logs through the
  DSView context (domain `sr`); its private context is dropped. One receiver
  gets both; a second one on libsigrok's context would double every line.
- **Module split** follows the spec (`[a-z_ ]+:` at the start, 40 characters
  at most). It also takes sentence-like prefixes: of 1065 lines of a demo
  launch, about 650 core/decoder lines got a module like `got decoder info`
  or `base decoder`. A stricter rule (no spaces) would leave those `null`.
- **libsigrokdecode's own `srd:` lines** (`Calling start() of all
  instances`) are printed by `core/libsigrokdecode/log.c` to stderr, not
  through xlog, so they are not in the file.
- **Exit record**: not written (no exit hook used).
- **Test processes**: `cargo test` gets `PXSTUDIO_LOG_DIR=target/test-logs`
  from `ext/pxstudio-core/.cargo/config.toml`; the headless runner of
  `nsh test` (executable `nsh-app-*-test`) logs to
  `$TMPDIR/pxstudio-test-logs`. Without these, every test process would add a
  file to the user's `logs/` and push their real history out (20 files kept).
