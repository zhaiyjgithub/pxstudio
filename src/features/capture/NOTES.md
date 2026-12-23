# P6 header and toolbar parity: notes for the orchestrator

This workflow (`p6-header-toolbar`) cannot edit DESIGN.md or docs/parity-matrix.md, so this file holds the
following: the parity table, the motion inventory, the redesign and reversal notes, the decisions on the open
points, and the edits made outside the files this workflow owns. Fold them into DESIGN.md and the parity matrix
at merge.

## Parity table

Reference sources: `DSView/PXTOOL/pv/view/logicsignal.cpp`, `view/header.cpp`, `view/trace.cpp`, `view/trace.h`,
`view/decodetrace.cpp`, `view/view.cpp`, `toolbars/samplingbar.cpp`, `dock/triggerdock.cpp`, `mainwindow.cpp`.

| PXTOOL function | What it does | PXStudio | Status |
|---|---|---|---|
| `LogicSignal::paint_type_options` (logicsignal.cpp:224-300) | Five 20px squares right of the name on every logic trace: rising, high, falling, low, either edge; the set one filled blue, the hovered one lighter | `TraceHeaders.tsx` `TriggerToggles`: five `IconToggle`s in the same order on each logic lane; the set one filled `primary`, hover `accent` wash | done (glyphs redesigned, see below) |
| `LogicSignal::mouse_press` (logicsignal.cpp:495-518) | A press on a square sets that condition; a press on the set one clears it (`NONTRIG`). One condition per channel | A press sets channel `i` of the simple pattern to `R`/`1`/`F`/`0`/`C`; a press on the set one sets `X` | done |
| `LogicSignal::commit_trig` + `TriggerDock::try_commit_trigger` (triggerdock.cpp:998-1048), called at `DSV_MSG_START_COLLECT_WORK_PREV` | The header conditions are the simple trigger: committed at start with `ds_trigger_set_en(true)` when any is set; ignored when the dock is on Advanced/Serial | The header writes the Rust simple pattern at once (`setLogicTrigger({...logic, enabled: true, simple})`, mode unchanged). The Trigger panel's Simple list reads the same pattern, so both always agree; on Advanced/Serial the simple pattern is kept and unused, as in PXTOOL | done |
| `Header::mousePressEvent` (header.cpp:284-287), `mouseMoveEvent` (header.cpp:473-477) | No trigger presses and no hover while a capture runs | The toggles are disabled while a capture runs, for a file (no trigger) and outside logic mode | done |
| `TriggerDock` warning "Trigger setted on multiple channels" (triggerdock.cpp:1018-1046) | A modal at start when more than one header condition is set | Not shown: the Trigger panel's count ("2 set") says it | redesigned (no modal, as DESIGN.md's trigger redesigns) |
| `paint_type_options` loop-mode grey (logicsignal.cpp:240-243) | Squares drawn grey in loop mode | Not done: the colour only; loop mode keeps the same toggles | not done |
| `Trace::paint_label` (trace.cpp:202-309) | A label at each trace's right: the channel index, `D` for a decoder, `M` for math, in the trace colour | `TraceBadge` at every row's right: the index, `D`, `M`; outlined in the trace (or decoder) colour | done |
| `DecodeTrace::paint_label` + `decoder_display_name` (decodetrace.cpp:99-115, 247-262) | The decoder's name (`1:I²C`) | The first row of each decoder shows `DecoderState.name` | done |
| `DecodeTrace::paint_type_options` (decodetrace.cpp:733-755) | The bound channel indexes right-aligned in the trigger area, as `0,1` / `3-0` | `decoderChannels()`: the same string algorithm (ported, including its order), over the channels in the decoder's own channel order (`Decoders.list()`) | done |
| `DecodeTrace` colour swatch (`DecodeColours`, decodetrace.cpp:139-143) | A swatch in the decoder colour | A swatch in the decoder's `decode-N` token | done |
| `SamplingBar::on_triggers_toggle` / `update_triggers_toggle_btn` (samplingbar.cpp:1854-1869), `View::set_triggers_visible` (view.cpp:1788-1797), `View::headerWidth` (view.cpp:1008-1013), `Trace::paint_label` collapsed branch | Leftmost toolbar button (`trigger-eye.svg` / `trigger-eye-off.svg`, "Show/Hide trigger settings"). Off: the header column collapses to the label strip (no swatch, name or trigger squares), the work-mode corner hides; saved in `AppConfig.appOptions.triggersVisible` (default on) | Leftmost toggle of the toolbar (`eye` / `eye-off`), the column collapses to the badge strip; saved in `Storage` (`waveform.triggersVisible`, default on). The work mode Select stays in the toolbar | done (work-mode corner: redesigned, it is not in the header here) |
| `LogicSignal::paint_type_options` collapsed dot (logicsignal.cpp:226-233) | A blue dot when a condition is set and the squares are hidden | Not drawn: in PXTOOL it lands at x = −8 of a 36px column, so it never shows | not done (invisible in PXTOOL too) |
| `SamplingBar` `_lbl_device`, `_lbl_smplrate`, `_lbl_buffer`, `_lbl_mode` (samplingbar.cpp:182-245, 329-338; `text-transform: uppercase` in themes/*.qss) | A caption left of each combo: DEVICE, SAMPLE RATE, BUFFER, MODE (设备, 采样率, 缓存, 模式) | A caption left of each Select (`t()`, upper case in English): Device, Work mode, Sample rate (Time/div in DSO), Buffer, Mode | done |
| `SamplingBar::_device_selector` (samplingbar.cpp:211-221) | Device combo in the toolbar | A Device Select in the Sampling group; switching asks to save first (`guard.requestDeviceSwitch`, as the title bar's device menu) | done |
| `_lbl_mode` visibility (samplingbar.cpp:1474-1500, 1689-1690) | MODE (and its combo) only in logic mode on a device (not a file) | Mode Select and caption shown in logic mode only, not for a file | done |
| `_instant_button`, `on_instant_stop` / `action_instant_stop` (samplingbar.cpp:259-274, 1342-1398) | "Instant" next to Start; in DSO "Single"; while its capture runs it reads "Stop" and stops it; disabled while a normal capture runs; hidden in analog mode | An Instant button after Start that runs `capture.instant` (shared with the menu and `i` / `mod+shift+r`). It reads Instant, Single in DSO, and Stop while its own capture runs, with the same enabled rules. It is left out in analog mode | done |
| Run/Instant button styles (samplingbar.cpp:397-424, 1747-1778: purple Start, red Stop, green Instant, grey disabled) | Coloured by state | Theme variants: primary Start, destructive Stop, secondary Instant, spinner while starting or stopping | redesigned (theme tokens) |
| `retranslateUi` Start label while an instant capture runs (samplingbar.cpp:380-387), `update_view_status` (1738-1746) | Start keeps "Start" and is disabled during an instant capture | Start/Stop stays the one Stop for any capture | redesigned (one Stop control; both stop the same capture) |
| Start/Instant at the right end of the capture strip (`lay->addStretch(1)` before them) | Right-aligned | Right after the settings (Sampling group), before File and View | redesigned (see "Toolbar order") |

## Redesign and reversal notes (for DESIGN.md)

- **Reversal of DESIGN.md line 60** ("Simple trigger set per channel by clicking trigger icons ... A channel list
  in the Trigger panel"). The user asked for PXTOOL's header trigger icons back (2025-12, "左边栏 ... 颜色块的右边会有对应的边缘
  icon，同时要对齐它的点击逻辑"). The headers now carry the five toggles with PXTOOL's click logic, and the Trigger
  panel keeps its per-channel Select list. Both write the same Rust simple pattern, so the panel's overview and
  Clear stay. The old objection ("no keyboard model") is gone: every toggle is a focusable toggle button with a
  name ("Rising edge on D0") and a pressed state.
- **Header trigger glyphs.** PXTOOL draws step lines. Lucide has no step glyphs. An edge is a bare arrow and a
  level is an arrow against its rail: rising `arrow-up`, high `arrow-up-to-line`, falling `arrow-down`, low
  `arrow-down-to-line`, either edge `arrow-up-down`. Every toggle has a hint with the condition's name.
- **Collapsed headers keep the badge strip** as PXTOOL does. PXTOOL's work-mode corner overlay is not in the
  header column here (it is the toolbar's Work mode Select), so it does not hide.
- **Capture buttons with state** (the user asked for richer styling than black icon actions). Start and Instant
  are labelled `Button`s in the toolbar's Capture group (`CaptureButtons.tsx`), not icon actions:
  - Start is `default` (primary fill) while idle.
  - While a capture starts it shows a spinner and "Starting…", and it can still stop the capture. While the
    capture records it is "Stop" in `destructive`. While the capture stops it shows a spinner and "Stopping…" and
    is disabled.
  - Instant is `secondary` ("Instant", "Single" in DSO). While its own capture runs it becomes a destructive
    "Stop".
  - The busy states set `accessibilityState.busy` (Starting). A disabled nsh-shadcn Button reports only that it is
    disabled, so Stopping is announced by its text. The screen reader names stay the commands' names ("Start
    Capture", "Stop Capture", "Instant Capture"), so the menu, the hint and the button agree.
  - Disabled buttons use shadcn's 50% opacity over the same variant, so they keep their meaning.
  - `src/ui` `Button` gained `busy` and `hint`. No new colour token was needed: primary, secondary and
    destructive are NSH's default theme tokens.
- **Toolbar order** (the user said placement need not follow PXTOOL): eye, Device, Work mode, Sample rate, Buffer,
  Mode | Start, Instant | File | View. The eye stays leftmost, as the user asked. The run buttons come right after
  the settings they use, so the toolbar reads left to right as configure, then run. They are the first labelled
  buttons, so the bar's one primary action is easy to find, and they stay put when the window narrows (File and
  View fold into More first). PXTOOL's right-aligned Start/Instant would need a spacer that `ui/Toolbar` does not
  have. At the left end of the toolbar they would sit far from the settings they run with.
- **Toolbar captions** are `text-xs uppercase text-muted-foreground`, PXTOOL's
  `device_bar_label` look. Chinese is not transformed.

## Open points decided

1. **Icon drawing (AGENTS.md icon rule).** Lucide glyphs from `nsh-icon-lucide`, listed in `src/ui/icons.ts`
   (`arrow-up-to-line`, `arrow-down-to-line`, `arrow-up-down`, `eye`, `eye-off` added) and drawn through `Icon`.
   They sit inside a new `src/ui` `IconToggle`: nsh/base `Toggle` with the toolbar toggle's classes, in two looks,
   `accent` (toolbar) and `primary` (the header's set condition, PXTOOL's blue fill). Drawing step lines out of
   bordered Views would be an app-made icon set, which the rule excludes.
2. **Where the eye state lives.** PXTOOL keeps it in the view and saves it in the app config
   (`View::set_triggers_visible` → `AppConfig::appOptions.triggersVisible`, `SaveApp()`; default `true`,
   appconfig.cpp:129). It belongs to the app, not to a session, a device or a session file, and the core never
   reads it. AGENTS.md's state-ownership rule covers device, session, capture, traces, viewport and cursors. This
   is a view preference like the row heights (`rows.ts`), so it is TSX state in `Storage`
   (`src/waveform/headers.ts`, key `waveform.triggersVisible`). No bridge call is needed.

## Motion inventory (written before the code)

| Change | Motion | Reduced motion |
|---|---|---|
| Header trigger toggle hover | `accent` wash, `instant` (`motionClass.wash`) | Instant |
| Header trigger toggle press | Scale 0.95 on the soft settle, `fast` (`pressClass.icon`) | No scale |
| Header trigger toggle set / cleared | `primary` fill fades in or out, `fast` (`motionClass.press` covers colours) | Instant |
| Same condition set from the Trigger panel | The header toggle's fill fades the same way (it reads the same Rust pattern) | Instant |
| Eye toggle on/off | `accent` fill fades, `fast`; glyph `eye` ↔ `eye-off` replaced in place | Instant |
| Header column collapse / expand | No motion: the width changes in one frame with the waveform (an animated width would re-lay out the renderer every frame) | Same |
| Instant ↔ Stop Instant glyph and label | Replaced in place, as Start ↔ Stop | Instant |
| Instant appearing / leaving with the work mode (analog) | No motion: it follows a mode switch that re-lays the whole toolbar | Same |
| Toolbar captions | Static | Same |
| Device Select | nsh-shadcn Select popup, as the other Selects | NSH skips it |
| Start (primary) → Starting (spinner) → Stop (destructive) → Stopping (spinner, disabled) → Start | Fill and text colours cross-fade, `fast` (`motionClass.press`); label and glyph replaced in place; the spinner turns while starting or stopping | Colours change at once; the spinner's turn is shadcn's, which NSH stops under reduced motion |
| Instant (secondary) ↔ Stop instant (destructive) | Same cross-fade, `fast` | Instant |
| Capture buttons disabled ↔ enabled | Opacity 50% ↔ 100%, `fast` | Instant |
| Capture button press | Scale 0.97 on the soft settle, `fast` (`pressClass.button`) | No scale |

## Edits outside the owned files (allowed by the orchestrator, check at merge)

- `src/shell/Shell.tsx`: the toolbar groups are now Sampling first (eye leftmost), then Capture
  (`CaptureButtons`: Start/Stop and Instant over `capture.toggle` and `capture.instant`), then File and View.
- `src/features/waveform/WaveformPanel.tsx`: the horizontal scroll bar's spacer is `traceHeaderWidth(...)` wide
  instead of a fixed `w-40`.
- `src/ui/`: `IconToggle`, and `busy` and `hint` on `Button` (Button.tsx; `IconToggle` is exported from
  index.ts, and both are shown in the Gallery's Buttons section). Five icons were added to icons.ts.
- `src/i18n/en.ts`, `src/i18n/zh-CN.ts`: new keys appended.

## Requests (files this workflow does not own)

- `docs/parity-matrix.md` row 11: done (toolbar button, label follows the mode).
- `DESIGN.md` line 60: replace with the reversal note above.

## Behaviour changes other tests see

- The Mode (collect mode) Select is hidden outside logic mode and for a file, as PXTOOL hides MODE. Capture.test's
  DSO lock check now looks at the Sample depth Select and checks that Capture mode is absent.
- The header column is 248pt wide with trigger toggles, 184pt without them (DSO, analog) and 36pt collapsed. Before
  this change it was always 160pt.
- Every header row ends in a badge (the index, `D`, `M`).

## Tests

- `src/waveform/TraceHeaders.test.tsx`: the five toggles set, replace and clear the channel's condition, and the
  Trigger panel shows the same condition both ways (a); a decoder's header shows its name, "0,1" for I²C and a `D`
  badge, and the badge stays when collapsed (b); the eye collapses the column to its badges, is stored, and is
  read back at start (c). There are also unit checks of `channelList` / `decoderChannels` / `parseVisible`.
- `src/features/capture/Capture.test.tsx`: each caption sits left of its Select on the same line, the eye comes
  first, the Chinese captions are 设备 / 采样率 / 缓存 / 模式, and File and View still fit at 1280pt (d). Instant
  runs a capture, reads Single in DSO and is absent in analog (e). Start/Stop changes look while a DSO capture
  runs, and Instant waits during a normal capture.
- `src/features/capture/CaptureButtons.test.tsx` (fixture with a set capture state, because the demo's captures end
  too fast to be seen running): primary Start, busy Starting that can still stop, destructive Stop, disabled
  Stopping, secondary Instant, the Stop of an instant capture with Start waiting, Single in DSO, none in analog.
