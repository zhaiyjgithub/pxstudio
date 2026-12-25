# Reading captured data (MCP design §6.4, §8, §11)

## Task 5.1 finding: `LogicSnapshot` can be walked edge by edge
`pv::data::LogicSnapshot::get_nxt_edge(index, last_sample, end, min_length, channel)` (the call
`pv::model::count_edges` makes in a loop) returns the next sample after `index` where the channel's
level differs from `last_sample`. It walks the snapshot's block tree (root, then leaf blocks, using
the per-block first/last bits and toggle masks), so runs of equal samples are skipped without
touching their bitmap. No fallback (reading the bitmap by block and finding edges ourselves) is
needed. `pv::model::logic_runs` (`core/pxcore/pv/model/measure.cpp`) is `count_edges`' loop that
keeps the edges instead of counting them. It has two limits worth knowing: the call takes the
snapshot's mutex per edge, and a sample is only an "edge" after the first sample of a read (sample 0
is never an edge).

## Bridge functions
| Function | Result |
| --- | --- |
| `api::logic_runs(channel, start, end, max_runs)` | `runs` (the level at `start`, then each edge in `(start, end]` with the level after it), `more` and `next_sample` (an edge follows the last run), `sample_count`, `sample_rate`. `max_runs` 1 to 1M. |
| `api::analog_block(channel, start, end, max_points)` | `min`, `max`, `avg` per block of `step` samples (the least step that gives at most `max_points` blocks, 1 to 1M), `kind`, `sample_count`, `sample_rate`. Oscilloscope values are mV (`DsoSignal::code_to_mv`, the formula of `get_voltage`); analog values are the snapshot's own. |

Both run on the core thread (so under the render lock) and refuse while a capture runs
(`captureInProgress`, as `count_edges`). Errors: `channelNotFound` (no enabled channel of that kind),
`noData`, `invalidRequest` (range outside the capture, or a size limit).

## Paging
`read_edges` asks the bridge from `start - 1` (the first run is then the level before `start`, and
is dropped), so an edge at `start` is the first one returned. `next_start_sample` is the sample of
the first edge not returned: a page that starts there repeats nothing and misses nothing.
`read_samples` on a logic channel returns runs, and its cursor is the same edge sample; the next
page's first run is that edge. `tests/mcp_data.rs` joins pages of several sizes and compares them
with one full read.
