# Log

The bottom Log panel (`src/features/log/`). PXTOOL reference: `pv/dock/logdock.cpp`, `logsearch.cpp`.

## Motion inventory

| Change | Motion | Reduced motion |
| --- | --- | --- |
| A message arrives | No motion: a row appears in a virtualized table that changes as fast as the core reports | Same |
| Level select opening | The Select popup (`src/ui/Select.tsx`, nsh-shadcn's 150 ms popup) | NSH skips it |
| Clear, search typing | No motion: the list changes at once | Same |
| Clear button disabling | `motionClass.state` color change from the Button | Button's own `motion-reduce` |

## Redesigns

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| A plain-text log with a Level combo (Error, Warning, Info, Debug, Verbose) | A table (time, level, message) with a level Select ("All messages", "Warnings and errors", "Errors only") | Rows can be filtered, selected and copied; the levels are the ones the core reports. |
| Search with Exact, Previous, Next and a match counter | Filter as you type | A narrowed list shows every match at once; stepping through matches in a long text is not needed. |
| Time as a log-file prefix | Arrival time of each message (`HH:MM:SS`) | The core's messages carry no time; the panel stamps them as they arrive. |

## Parity

| PXTOOL function | Status | Note |
| --- | --- | --- |
| Show the core's messages | done | `Core.messages()` (the last 100); the panel keeps its own buffer of 1000, made when the shell mounts, so it holds messages from the start, shown or not. |
| Level filter | redesigned | Error, Warning, Info (the core's levels), threshold semantics as PXTOOL's combo. Saved in Storage `pxstudio.log.v1`. |
| Debug and Verbose levels | needs core | The core reports only info, warning and error. |
| Search | redesigned | Filter as you type, case-insensitive. |
| Exact match, previous / next match, match counter | not done | Replaced by the filter. |
| Clear | done | Clears the panel's buffer only: the core has no clear, so `Core.messages()` keeps its list. |
| Time stamps | redesigned | Arrival time in the panel. |
| Save log to a file, append mode (`ableSaveLog`, `appendLogMode`) | needs core | The log is the core's (`pv/log.cpp`); the bridge exposes no log file option. |
| Toasts for messages | done | The shell already shows them (`showMessages`). |

## Open points

- Requests for the orchestrator: levels Debug and Verbose, a timestamp and a clear in `App.messages`, and the log-file options in the bridge.
- The Fixture replaces `messages` with a signal the test adds to; the real core emits messages only from device events a test cannot cause on demand.
