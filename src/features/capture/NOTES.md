# Capture feature notes (P5)

## Motion inventory

| Element | Motion |
| --- | --- |
| Interval popover (open, close) | The nsh-shadcn `Popover` defaults (fade and scale in, out). No custom animation. |
| Interval button (appears when Repeat is on) | None. It is present or absent with the mode. |

## Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Modal "Interval(s)" dialog (spin box and slider) shown when Repeat is chosen | A popover on an "Interval" button beside the Capture-mode select. Choosing Repeat opens it; OK sets the interval and the mode. The button stays while Repeat is on so the interval can be edited later. | One modal fewer, and the interval is editable after the mode is chosen. |
| Demo and stream mode: interval fixed at 0.1 s without any UI | Same behaviour. No button. | A fixed value needs no control. |

## Parity

| PXTOOL function | Status | Note |
| --- | --- | --- |
| Repeat interval (parity matrix row 9, §4 B3) | Done on the demo. The non-demo path (popover, OK sets interval and mode, Cancel/Escape leaves the mode) is built but needs hardware to run. | The core rounds to 0.1 s and accepts 0.1 to 10 s, as PXTOOL's spin box. |
| PXTOOL's slider (0 to 10, whole seconds) | Done | Kept in sync with the number field; the slider's 0 maps to the 0.1 s minimum. |
| Demo pattern flips to `protocol` (Single) or `random` (Repeat, Loop) on a mode change | Not done | PXTOOL does this in `on_collect_mode`; out of scope for B3. |

## Open points

- The interval popover's hardware path cannot run in the headless tests (the demo is fixed).
