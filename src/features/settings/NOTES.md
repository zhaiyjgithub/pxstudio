# Settings: notes
## Display options (FEAT-003 item 5, parity rows 45, 118, 129)
PXTOOL's Display options dialog (`applicationpardlg.cpp`) has these options for the logic view. Each
was read against its use in PXTOOL and against PXStudio's design.
| PXTOOL option | State | Why |
| --- | --- | --- |
| Quick scroll (`quickScroll`, a fast drag released keeps the view moving) | Dropped | DESIGN.md (waveform motion inventory): "Drag pan, cursor drag: none: follows the pointer, no inertia on release". The option names that inertia, so there is nothing for it to switch |
| Auto scroll latest (`autoScrollLatestData`) | Kept: Settings > General > Display "Follow the newest data" | While a loop or stream capture runs in logic mode, the core scrolls the view so the newest data is at the right edge (`ViewState::scroll_to_logic_last_data`, on the 30 Hz real-time refresh). Off leaves the view where it is |
| Used abort data (`swapBackBufferAlways`) | Kept: "Keep an aborted repeat capture" | In Repeat mode, stopping while a later capture runs normally drops that capture and keeps the last complete one; on, the running capture's data is shown. This is the core's own code path (`sigsession.cpp`), which now reads a defined value |
| Trig pos in middle (`trigPosDisplayInMid`) | Kept: "Trigger in the middle" | When the trigger arrives (`ViewState::set_trig_index`), the view centres on it |
| Profile in bar (`displayProfileInBar`) | Dropped | PXStudio has no such bar; the device and configuration live in the title bar and the Session menu. Row 129's fifth option, which the row's own note leaves out ("bridge for the first four") |
| Font size, warn on multiple triggers, translate decoder dialog | Not display options of the core; font size is the shell's density, the others are other rows | Out of this item |
### Motion inventory
None. Three switches that change at once; the dialog's own open and close are nsh-shadcn's.
### Behaviour
- Defaults are PXTOOL's: follow on, trigger in the middle on, aborted data off. The core had never
  loaded PXTOOL's settings, so `AppConfig::Instance().appOptions` was uninitialised memory; the
  bridge now sets all of it at startup (`init_app_options`).
- The values live in the core (`App.displayOptions()`, `App.setDisplayOptions()`); the dialog reads
  them back after a change. The three are kept in Storage (`pxstudio.display.v1`) and applied again
  when the settings controller starts (at launch, with the commands).
### PXTOOL UI | Redesign | Reason
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| A "Display options" dialog of its own, grouped Logic and Scope, with a restart note | A "Display" group on Settings > General, a switch and a line of help per option; a change applies and is saved at once | One Settings dialog; no OK/Cancel; each option says what it does |
| Terse labels ("Used abort data", "Auto scoll latest") | Labels that say the effect | The names meant nothing without the manual |
### Parity
| Row | State |
| --- | --- |
| 45 Quick scroll, auto scroll latest data, used abort data | Auto scroll and used abort data done; quick scroll dropped (no inertia by design) |
| 118 Trig pos in middle | Done |
| 129 Display options dialog | Done for the first four as the row says: three kept, quick scroll dropped; profile in bar dropped |
### Open points
- The trigger centring and the aborted-data option cannot be seen on the demo device in a Rust test:
  the demo gives no trigger sample and its repeat captures finish in milliseconds, so a stop never
  lands inside one. Centring is covered by `pxcore_session` (ctest) on `ViewState::set_trig_index`;
  the flag's round trip by `tests/display.rs`.
### Tests
- `tests/display.rs`: defaults, round trip, auto scroll on and off against a loop capture on the demo.
- `core/pxcore/test/test_session_headless.cpp`: trigger centring on and off.
- `Settings.test.tsx`: the switches show the core's values, send each change and save it, saved
  values apply at start, bad saved data, Chinese names.
### Needs hardware
- Aborted repeat capture with real data (a slow device so a stop lands inside a capture).
- Auto scroll on a stream-mode device (the demo's loop mode stands in for it).
- Trigger centring from a real trigger event.
