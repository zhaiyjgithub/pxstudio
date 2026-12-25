# MCP panel: notes for DESIGN.md

To be merged into `DESIGN.md` by the orchestrating session, then this file is deleted.

## What was redesigned, and why

| PXTOOL / the old panel | PXStudio | Reason |
| --- | --- | --- |
| An on/off switch plus a Restart button | Three buttons: Start, Stop, Restart. Start is on while the server is off, Stop while it runs, Restart always. | A switch cannot say "it tried and failed". When the port is taken the switch would snap back; with Start the user fixes the cause and presses it again. |
| A badge ("Running"/"Stopped") | A status dot (success, muted, destructive) with the state, and the address under it | The dot reads at a glance; the address is the thing the user copies. |
| Port conflict: a message box or nothing | A destructive `Alert` in the panel: "Port 10110 is in use", what to do, and the system's text as details | The reason stays on screen while the user acts on it. It is the status, not a toast. |
| "Open Web Console" button | Removed | The web console is out of scope (decision 5): a button that does nothing is worse than none. |
| No call history | A table of the last 50 calls: time, tool, result (OK or the error code), milliseconds | The user can see what an AI tool did to the session without opening the log. The core keeps the list; the table is the shared `DataTable`. |
| Connect commands | Kept, with their Copy buttons | Unchanged. |

The core reports `reasonCode` (`portInUse`, `bindFailed`, or empty) and the system's English text as `reason`; the panel translates the code and shows the text only as details.

## Motion inventory

| Where | What moves | How | Reduced motion |
| --- | --- | --- | --- |
| Status dot | Colour changes between muted, success and destructive when the state changes | `motionClass.wash` (colour transition, 120 ms, ease-out) | No transition |
| Start / Stop / Restart | The pressed button shows a spinner in place of its icon and reads as busy; the other two are disabled meanwhile | The shared `Button` `busy` state and press scale (`motionClass.press`) | No scale, the spinner stays (it is state, not decoration) |
| Failure alert | Appears and disappears with the state; no animation of its own | none | none |
| Copy | The icon becomes a check and the label "Copied" for 1.5 s | Same as before the redesign | unchanged |
| Calls table | A new call is a new top row; the table does not animate rows | none | none |

## Needs from the orchestrator

- `src/shell/panels.tsx` is unchanged: `McpPanel` takes an optional `source` (for tests) and `<McpPanel />` is the real server.
- `ext/pxstudio-core/src/exports.rs` is unchanged. The `Mcp` module lives in `src/mcp/exports.rs` and is registered with one line in `lib.rs`; the merge only needs that line kept.
