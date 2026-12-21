# Log

## Motion inventory

The search row gains a checkbox, two icon buttons and a text. They use the ui layer's press feedback; the selected row's fill is the DataTable's own. No new motion.

## Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Log search dialog with Find Next / Previous | The filter field of the panel gets Exact, Previous, Next and an "n of m" position | One place; the filter and the stepping share one query |

## Parity

| Matrix row | Status | Notes |
| --- | --- | --- |
| 86 log keyword search, previous/next, exact | Done | The matches are the rows `log.shown()` keeps. Exact is case-sensitive and whole word. Enter in the field goes to the next match; the Previous button goes back. F3/F4 stay the cursor keys (shell), so the match keys are not F3. |

## Requests

None.
