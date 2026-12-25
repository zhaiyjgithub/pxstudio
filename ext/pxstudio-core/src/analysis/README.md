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
# Waveform analysis (MCP design §6.7, tasks 6.2–6.3)
Pure computation on run iterators (the first run is the level at the range's start, each later run an edge):
no device, no bridge, no NSH. `mcp/tools/analysis.rs` feeds it from the bridge a chunk at a time.
| File | Functions |
| --- | --- |
| `common.rs` | `segments` (stretches of one level; a stretch cut by the range's start or end is `open_start` / `open_end`), `edges`, `Welford`, `Summary`, `Capped` |
| `signal.rs` | `analyze_signal`, `find_glitches`, `find_stalls`, `find_jitter` |
| `timing.rs` | `measure_delay`, `check_setup_hold` |
| `baud.rs` | `estimate_baud_rate` |
| `dso.rs` | `dso_stats` (Vpp, mean, RMS, levels, overshoot, 10–90% rise/fall time), `fft_peaks` |
Everything is in samples; callers convert thresholds with the sample rate. Choices the tests pin down:
- A pulse is a complete stretch (both ends are edges). The first and last stretch of a range are not pulses,
  so they are in no pulse width, glitch or histogram, but they are in the duty cycle, the longest idle time
  and (marked open) in the stalls.
- Periods are between rising edges; with fewer than two rising edges, between falling edges.
- A glitch is strictly narrower than the threshold; a stall is at least as long as it.
- The pulse histogram has 16 bins, bin `i` from `10^(i/2)` ns (bin 0 takes everything shorter, bin 15 longer).
- `measure_delay`: a `to` edge at the same sample as a `from` edge counts for it (delay 0); a `to` edge at
  the same sample as the next `from` edge belongs to the next one.
- `check_setup_hold`: setup is the time since the last data edge strictly before the clock edge, hold the
  time to the next data edge at the same sample or later (so a data edge on the clock edge is hold 0). A time
  that cannot be read is not a violation. A clock edge whose hold time was long enough before the next
  data edge is settled without reading it, which keeps memory O(1) when the data never changes.
- `estimate_baud_rate`: widths are grouped into clusters (a cluster takes widths up to 1.25 times its
  shortest); the shortest cluster with at least 1% of the pulses (and 2) gives the bit width as its mean.
  Confidence is (1 - std/mean) times the share of pulses that are a whole number of bits (within 0.2 bit).
- `fft_peaks`: `api::functions` returns only the FFT's options, not its bins, so the spectrum is computed
  here (Hann window, radix-2, at most 65536 points, parabolic peak interpolation). This differs from design
  §6.7, which takes the peaks from `api::functions`.
## Reading in chunks and jobs
`RunReader` (in `mcp/tools/analysis.rs`) asks the bridge for at most 1M runs at a time, so each chunk takes
the core thread once. A chunk after the first starts one sample before the edge it continues at (its first
run is the level before the edge and is dropped), as `read_edges` pages do. A reader ends early at an error
or when its job is cancelled; the scan then finds the cause in `Env::check`. Before a scan runs, 10000 runs
are read and the edge count of the range extrapolated from them; more than 50 million edges makes the
scan a job (`background: true` makes any scan one).
