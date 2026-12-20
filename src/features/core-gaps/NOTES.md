# Core gaps: integration notes

Cross-item notes for the p5-core-gaps branch (items 1 to 4 have their own
NOTES.md in `src/features/files`, `src/features/capture` and
`src/features/trigger`).

## Known flaky test (not this branch's)

`src/shell/Shell.test.tsx` "the application menu's shortcut starts a capture
(Mod+R)" loses the first Mod+R pressed right after `setWorkMode("dso")`
resolves: `toggleCapture` never runs although Start Capture shows enabled; a
press about 50 ms later starts the capture. "the zoom actions drive the view"
fails as its knock-on, because the demo is left in oscilloscope mode.

- It also fails with every `src/` file at base 5a9aa64 (current Rust): the full
  Shell file failed in 1 of 2 runs, and the Mod+R test failed run alone.
- Likely cause, not confirmed in the nsh-testing source: the headless runner
  picks the shortcut from an application menu the app has just replaced.
- `src/shell/**` is outside this branch. Request to the orchestrator: fix the
  test on nsh-build after the merge (wait for the mode to show, plus a frame,
  before Mod+R), and check whether a real user can lose the same shortcut right
  after a mode switch.

## Integration run (iteration 1)

`nsh check` clean; `nsh build` no warnings; `cmake --build core/build` ok;
`ctest --test-dir core/build` 8/8; `cargo test` (ext/pxstudio-core) all
binaries pass; `nsh test` 156 tests: 153 passed, 2 failed (the two above),
1 skipped. No seam between the items was found.
