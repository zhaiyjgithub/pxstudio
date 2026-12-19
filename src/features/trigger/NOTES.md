# Trigger (P5)

The Trigger sidebar panel (`trigger` in `src/shell/panels.tsx`, icon `flag-triangle-right`) and the trigger state while capturing (status bar). PXTOOL reference: `pv/dock/triggerdock.*` (logic), `pv/dock/dsotriggerdock.*` (oscilloscope), `pv/toolbars/trigbar.*` (when the trigger is offered), `pv/view/viewport.cpp` (`paintProgress`: "Waiting for Trigger!", "Triggered!", "Trig'd", "Auto"), `pv/model/logicsignal.cpp` (`commit_trig`: the simple trigger per channel).

## Bridge

- `Session.trigger()`: an accessor of `TriggerState { capabilities, logic, dso }`, refreshed on device, mode and signal changes and on the new `TriggerChanged` core event (so every JS realm sees a change).
- `Session.setLogicTrigger(LogicTrigger)`: `enabled`, `position` (percent before the trigger), `mode` (`simple` / `advanced` / `serial`), `simple` (one symbol per channel, channel 0 first: `0 1 X R F C`), `stages` (advanced: two patterns, inverts, `or`/`and`, contiguous, count), `serial` (start, stop, clock flags, data channel, data value, bits). Applied through libsigrok's `ds_trigger_*` in TriggerDock's order; validated first, so a refused trigger leaves the old one in place. Refused while capturing (`captureInProgress`), outside logic mode and for a file (`invalidState`), advanced/serial without the capability or in stream mode (`configNotSupported`).
- `Session.setDsoTrigger(DsoTrigger)`: `position` (1–99 %), `source` (`auto`, `ch0`, `ch1`, `ch0AndCh1`, `ch0OrCh1`), `slope`, `channel`, `margin` (noise sensitivity 0–15), `holdoffNs` (0–10 s; the model converts to the device's 10 ns unit, as PXTOOL does). Allowed while the scope runs, as in PXTOOL; refused during an instant capture. A source whose channel is off is refused ("Disabled channels cannot be used for triggering").
- `TriggerCapabilities`: `logic` / `dso` (the device's mode), `editable` (not a file), `advanced`, `stream`, `channels`, `maxStages` (16), `minPosition`/`maxPosition` (1–90, less when the hardware depth is below the sample depth, 1 in stream mode, 1–99 in DSO), `dsoFields` (settings the device reports).
- `CaptureStatus.triggerPhase`: `none`, `waiting`, `triggered`, `auto` (DSO without a source).
- The trigger mark on the waveform was already drawn by the renderer from `ViewState.triggerSample` (`trigger` token); nothing new there.

## Motion inventory

| Change | Motion | Reduced motion |
|---|---|---|
| Mode switch (Simple / Advanced / Serial) | nsh-shadcn `Tabs`: the selection fill moves natively; the form below swaps in place | NSH jumps |
| Position slider drag | Follows the pointer; the number field updates without animation | Same |
| Stage added / removed | No motion: the stage list reflows at once (rows of a data list; nsh/base has no keyed enter/leave) | Same |
| Condition Select, source Select open / close | `ui/Select` popup transition (fade, scale, 150 ms) | NSH skips it |
| Pattern field invalid | Destructive border and ring appear without a transition; the error text appears in place | Same |
| Controls lock while capturing | Disabled opacity changes without a transition | Same |
| Status bar "Waiting for trigger" | The status dot breathes as for recording (`animate-pulse`); the text is replaced, never animated | Dot still |
| Icon buttons (add stage, remove stage, clear conditions) | `IconButton` press scale and wash | No scale |
| Error toast | Sonner's slide | NSH skips it |

## Redesigns

| PXTOOL UI | Redesign | Reason |
|---|---|---|
| Simple trigger set per channel by clicking trigger icons in the waveform's signal headers (`LogicSignal::set_trig`), with no overview | A channel list in the Trigger panel: one condition Select per channel (Any, Low, High, Rising, Falling, Either edge), a count of the conditions set, and Clear | The whole trigger is visible and editable in one place; the headers had no keyboard model and no summary |
| Simple / Advanced radio buttons, then a Stages combo box and a vertical tab per stage (16 tabs, disabled past the count), then Stage / Serial tabs | One `Tabs` control: Simple, Advanced, Serial. Advanced is a list of stage cards with Add and Remove; Serial is one form | Three nested selectors collapse to one; only the stages in use are shown; the trigger mode is the tab that is shown (PXTOOL's tab index decided ADV vs SERIAL implicitly) |
| `PopupLineEdit` patterns with an input mask, MSB first (`15 ---- 8 7 ---- 0`), a 32-channel second line | A pattern field per pattern, channel 0 first (the order of the channel list), any length up to the channel count, padded with `X`; invalid symbols show an inline error; one line for 16 or 32 channels | Same order as every other channel list in the app; no mask fighting the cursor; the error says which symbols are allowed |
| Inv combo boxes `==` / `!=` | A "Not" checkbox per pattern | A yes/no choice is a checkbox; `!=` read as a comparison |
| Logic combo box Or / And plus a "Contiguous" checkbox | A `Select` (Or / And) and a checkbox, in the stage card | Kept, labelled |
| Position slider + spin box with a % that only lived in the label | `Slider` and `NumberInput` with a `%` unit, range from the device (`maxPosition`) | One value, two ways to set it; the range follows the hardware depth as PXTOOL computed it |
| Advanced radio button disabled, plus a modal "Stream Mode Don't Support Advanced Trigger!" when chosen anyway | The Advanced and Serial tabs are disabled with a line that says why (stream mode, or the device has no advanced trigger) | The reason is visible before the user tries; no modal |
| Trigger dock edits applied at capture start (`commit_trigger` from the session) | Each change is applied to the core at once (`setLogicTrigger`); a pattern field applies as soon as it holds a valid pattern (shorter ones are padded with `X`) | The core holds the state (AGENTS.md); what the panel shows is what the next capture uses |
| DSO dock: five source radio buttons, two slope radio buttons, hold-off spin box + unit combo + slider, margin slider | Source and slope as `Select`s, hold off as `NumberInput` with a unit `Select` (s, ms, µs), noise sensitivity as a `Slider` with its value | One control type for a choice from a list (as the toolbar's sampling Selects); a typed hold-off value instead of a 0–999 slider whose step depends on the unit |
| Disabled-channel source: a modal, then the source falls back to Auto | The core refuses it; a toast says "Disabled channels cannot be used for triggering" and the source stays | No modal; nothing changes behind the user's back |
| "Waiting for Trigger! n% Captured" / "Triggered!" drawn in the middle of the waveform; "Waiting Trig" / "Trig'd" / "Auto" in the DSO view | The status bar says "Waiting for trigger", "Triggered" or "Auto" next to the capture state while a capture runs; the panel says it too | One place for capture state; the waveform stays readable |

## Parity with PXTOOL

| PXTOOL function | PXStudio status | Note |
| --- | --- | --- |
| Trigger offered in logic and DSO modes, hidden in analog (TrigBar `reload`) | done | The panel explains that analog mode has no trigger |
| Trigger dock locked while capturing (logic) | done | Logic controls disabled with a reason; the core refuses changes |
| DSO trigger editable while the scope runs (non-instant) | done | `setDsoTrigger` allowed while running |
| Trigger position 1 … 90 %, capped by hardware depth, 1 in stream mode | done | `capabilities.maxPosition` |
| Simple trigger per channel: X, 0, 1, R, F, C | redesigned | Channel list with condition Selects |
| Simple vs advanced mode | redesigned | Tabs |
| Advanced: 1–16 stages | redesigned | Stage cards, Add / Remove |
| Advanced: two patterns per stage, inverts, Or / And, contiguous, count | done | Per stage card |
| Serial trigger: start, stop, clock flags, data channel, data value, bits 1–16 | done | Serial tab |
| Serial data value as hex (`_serial_hex_lineEdit`, "Input hex") | not done | The data value is a pattern field only |
| 32-channel devices (ext32 pattern lines) | done | Patterns have one symbol per channel up to 32 |
| Advanced trigger refused in stream mode | redesigned | Tabs disabled with the reason; the core refuses too |
| Advanced trigger only where the device supports it | done | `capabilities.advanced`; the demo now lists `SR_CONF_HAVE_ADVANCED_TRIGGER` as its config already answered |
| Trigger settings saved in and restored from a session file (`get_session` / `set_session`) | needs core | The session file's `trigger` object is not written or read by the bridge; the trigger lives for the app run only |
| DSO: horizontal trigger position 1–99 % | done | |
| DSO: source Auto / CH0 / CH1 / CH0&CH1 / CH0\|CH1 | done | |
| DSO: refuse a source whose channel is off | done | Core refusal, toast |
| DSO: channel (`SR_CONF_TRIGGER_CHANNEL`) | done | Select of the DSO channels |
| DSO: slope rising / falling | done | |
| DSO: hold off time with unit | redesigned | NumberInput + unit Select |
| DSO: noise sensitivity 0–15 | done | Slider |
| DSO: position disabled for a file | done | `capabilities.editable` |
| "Waiting for trigger" / "Triggered" while capturing | redesigned | Status bar and panel, from `CaptureStatus.triggerPhase` |
| "n% Captured" after the trigger | done | The status bar's existing progress percentage |
| Trigger mark on the waveform | done | Drawn by the renderer (P4) from `ViewState.triggerSample` |
| Auto-trigger on a channel from the DSO view (`auto_trig`) | not done | A DSO view action; comes with the oscilloscope step |
| Trigger time shown in the time ruler / trigger-relative time | not done | Times are counted from the first sample (see the Measure notes) |

## Open points

- The demo device does not run a logic trigger: its captures report `triggered: false` and no trigger sample, and the "Triggered" phase shows once data arrives. The bridge tests check the configuration round trip, the phase while running and the refusals; a real trigger position needs hardware.
- The demo's DSO accepts the position, source and slope but not the channel, hold off or noise sensitivity; setting those on the demo returns `configNotSupported` and the panel shows the core's message. `capabilities.dsoFields` lists only what the device reads back (on the demo, `position`), so the panel does not disable by it.
- There is no enable switch: as in PXTOOL, a simple trigger with no condition is no trigger, and Advanced / Serial are always armed; the panel sends `enabled: true` with each change. An instant capture (`mod+shift+r`) starts with the libsigrok trigger off, as PXTOOL's `try_commit_trigger` does (`ds_trigger_set_en(0)`), and the next normal capture puts the stored trigger back; `Session.trigger()` keeps reporting the stored one.
- Test limits on the demo: it refuses hold off, so a successful hold-off change is covered by the Rust unit test of the 10 ns conversion and the UI test covers the refusal and the unit Select; it has no stream mode and no device-less state, so the stream notice and the "Open a device" text are not driven by a test (the simple-only notice is, through a file).
- Core race (not fixed here, outside the bridge): on the demo, a Stop pressed right after a DSO Start (before the first frame) can leave libsigrok's collect thread running, and the capture never ends. It is not caused by the trigger; `tests/trigger.rs` and `Trigger.test.tsx` wait for the first frame before stopping. Worth a core issue: `SigSession::stop_capture` against a collect thread that is still starting.
- Debug warnings: nsh-shadcn 0.1.3 `Tabs` logs "a signal was written in a component body" twice when it mounts (a window with only `<Tabs value="a">…</Tabs>` repeats it; `Slider` and the panel's own code log none). Same class as the known nsh/base Toolbar/DockArea/MenuBar warnings; worth adding to DESIGN.md's known issues.
- Not seen in a real window: `nsh run` in this worktree fails to build (`nsh-testing 0.10.0` against `nsh-dev 0.10.1`, E0004 `TestStep::PressButton`, as in the Measure step). Light and dark look, and the Tabs/Slider motion, are to be checked in the main checkout after the merge; everything else is covered headless (`Trigger.test.tsx`).
- Trigger settings are not part of the session file yet (parity row "needs core"). A bridge change: write `LogicTrigger`/`DsoTrigger` into the session JSON on save and apply it on open.
- Requests for the orchestrator (files this step may not edit):
  - DESIGN.md: add a "Trigger (P5)" section from this file (bridge surface: `Session.trigger`, `setLogicTrigger`, `setDsoTrigger`, `CaptureStatus.triggerPhase`, the `TriggerChanged` event), and the redesign rows above.
  - `src/shell/commands.ts` / `menu.ts`: a Capture menu item "Trigger Settings…" that shows the Trigger panel (`mod+alt+2` already does), and "Clear Trigger" (sets the simple trigger to all `X`).
