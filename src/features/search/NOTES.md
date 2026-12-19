# Search (P5)
The Search sidebar panel (`search` in `src/shell/panels.tsx`, icon `search`): find where the captured logic data matches a pattern, and move the waveform there. PXTOOL reference: `PXTOOL/pv/dock/searchdock.*` (the dock: per-channel pattern editor, Previous / Next, Search All, result table), `PXTOOL/pv/dialogs/search.*` (the older pattern dialog), `PXTOOL/pv/view/view.cpp` (`zoom_to_search_pos`), `PXTOOL/pv/data/logicsnapshot.*` (`pattern_search`, `pattern_search_all`).
## Bridge
- `Session.search(from, forward, pattern)`: the next (`forward`) or previous sample where `pattern` matches, strictly after or before `from`; `null` when there is none. `pattern` has one condition per channel, channel 0 first, the symbols of the trigger: `0` low, `1` high, `X` any, `R` rising, `F` falling, `C` either edge. A hit is the sample where the levels hold, or where the edge is (the first sample after the change).
- `Session.searchAll(pattern, limit?)`: every match in order, at most `limit` (default 10000, as PXTOOL; 1 to 1,000,000), as `SearchResult { hits, truncated }`; `truncated` says there were more.
- Both are built on `LogicSnapshot::pattern_search`. `searchAll` calls it once per hit instead of using `pattern_search_all`, so two edges on consecutive samples are not missed. A channel without data is left out of the pattern, as the core does. Refusals: `noData` (no logic data), `captureInProgress` / `sessionBusy`, `invalidRequest` (a bad symbol, no condition on a channel with data, a bad limit).
- Both run on the core thread and finish before they answer. `pattern_search` cannot be interrupted, so there is no cancel; the limit and the cost of one pass over the capture bound the work. PXTOOL showed a modal progress dialog without a cancel button; the panel shows a "Searching" state on the button instead.
- Searching with the core's `from` strictly excluded means a level pattern that matches sample 0 is only found by a search that starts before it. The panel's first search starts at the left edge of the view; a hit at sample 0 shows in Search All.
- Core code is unchanged (`core/` has no edits), so no ctest case. `ext/pxstudio-core/tests/search.rs` covers it on the demo device.
## Motion inventory
| Change | Motion | Reduced motion |
|---|---|---|
| Condition Select open / close | `ui/Select` popup transition (fade, scale, 150 ms) | NSH skips it |
| Search runs | The button shows its busy state (disabled, label "Searching…"); no spinner on the result list | Same |
| Results appear / are cleared | No motion: the list is the rows of a data table; the count text is replaced | Same |
| Hit selected (Previous, Next or a result row) | The waveform jumps to the hit (`setScaleOffset`, no glide: a search may move across the whole capture); the row selection fill follows the hit (`DataTable` row transition, 120 ms) | Fill without the transition |
| Pattern edited | The result list is cleared at once (it answered another pattern); no motion | Same |
| Icon buttons (Clear) | `Button` press scale and wash | No scale |
| Error toast | Sonner's slide | NSH skips it |
No number here changes at the sample rate; hit times are shown as text and never animated.
## Redesigns
| PXTOOL UI | Redesign | Reason |
|---|---|---|
| A summary line with a pattern string (`01XR…`), a search icon that expands a grid of channel name, index and a one-character edit with an input mask | A channel list in the panel: one condition `Select` per channel (Any, Low, High, Rising, Falling, Either edge) with the channel's name and color, a count of the conditions set, and Clear | The pattern is visible and editable in one place; a one-character masked line edit has no keyboard model (the mask swallowed deletes) and offered no list of what the symbols mean. Same control as the Trigger panel's channel list |
| A toggle row that collapses the editor, so the results table could use the room | The conditions and the results are one scrolling panel; the sidebar can be made taller or the panel scrolled | One layout rule for every sidebar panel; no hidden state that decides what a button does |
| Previous / Next walk the results list when it has rows, else search from a "search cursor" kept in the view; both messages are modal boxes ("Pattern not found!", "Already at the last result.", "Search cursor at the end position!") | Previous and Next always ask the core (`search`) from the last hit, or from the left edge of the view before the first one; when the result list holds that hit its row is selected. A miss is a line under the buttons ("No later match"), not a modal | The two modes gave different answers when the list was truncated; one rule is predictable, and the list stays a view of the answer. No modal for an ordinary outcome |
| Search All shows a modal progress dialog, then a table of index, time and sample, then jumps to the first result | Search All fills a virtualized table (`#`, Time, Sample) and shows "n results" (or "10000 results, more exist"); it jumps to the first result as PXTOOL does | Same content; the table is the shared `DataTable`, keyboard and screen-reader operable |
| `MsgBox` "No Sample data!" | The panel's empty state: "Capture or open data to search it" with the controls disabled | The reason is visible before the user tries |
| `zoom_to_search_pos`: zoom to about 5 samples per pixel when the view is zoomed far out, keep the zoom when it is already close, put the hit in the middle | The same rule, in the panel through `Session.setScaleOffset` (the shell reads `viewState`) | Behaviour kept |
| A search cursor line and a hit marker drawn in the waveform | Not drawn (see open points) | Needs the waveform renderer to draw a marker; the view is centered on the hit instead |
## Parity with PXTOOL
| PXTOOL function | PXStudio status | Note |
| --- | --- | --- |
| Pattern per channel: `0 1 X R F C` | redesigned | Condition `Select` per channel |
| Only logic channels with data take part | done | The list shows the captured logic channels; the core leaves out the others |
| Previous | redesigned | Core `search` backwards; a miss is a line of text |
| Next | redesigned | Core `search` forwards |
| Search All, capped at 10000 | done | `searchAll`; "more exist" when truncated |
| Result count | done | "n results" |
| Result table: index, time, sample | done | Time uses the sample rate |
| Click a result to jump to it | done | Row selection moves the view |
| Jump to the first result after Search All | done | |
| Zoom to about 5 samples per pixel when zoomed out | done | See redesigns |
| "No Sample data!" / "Pattern not found!" messages | redesigned | Empty state; a line of text |
| Progress dialog while searching | redesigned | Busy button; no cancel (PXTOOL had none) |
| Pattern kept per session and restored when the device is back (`save_state`, `restore_state`) | redesigned | The pattern and answers outlive the panel while the app runs (`state.ts`); another device clears the pattern, a new capture clears the answers. Not kept per device |
| Search cursor drawn in the waveform at the hit | not done | Needs the waveform to draw a marker (an open point) |
| Search in decoder annotations (the Protocol list) | not done | PXTOOL's search dock did not have it either; the Protocol list is a separate feature |
| Search in analog or oscilloscope data | not done | PXTOOL's pattern search is logic only; it needs core work for other data |
## Requests for files this step does not own
- `src/shell/commands.ts` and `src/shell/menu.ts`: commands "Find Next" and "Find Previous" (suggested keys F3 and Shift+F3) and a "Search" entry in the View menu that opens the panel. The panel's buttons carry no key hints until the commands exist.
- `DESIGN.md`: a Search section (the bridge above, the motion inventory and the redesign rows), and the Bridge surface rows for `Session.search` and `Session.searchAll`.
## Open points
- A hit marker in the waveform (a line at the current hit, token `primary` or a new `search` token), drawn by the renderer from a sample the view state holds. It needs a field in the view state and the renderer; it is the one thing PXTOOL drew that the panel does not.
- The first search starts at the left edge of the view; PXTOOL started at sample 0 until a hit was found. If a user expects "from the start", a "From start" option is a small addition.
- Mixed patterns (an edge and a level together) search backwards with the level checked one sample before the edge's sample, as PXTOOL's core does; forwards it is checked at the edge's sample. The panel does not hide this; it matters only for patterns that mix both kinds.
- Search runs for as long as one pass over the capture takes and cannot be cancelled (a large capture with a pattern that never matches). A cancel needs an interruptible `pattern_search`.
