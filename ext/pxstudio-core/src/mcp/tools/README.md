# The 17 PXTOOL-compatible tools

Names and `inputSchema`s are PXTOOL's (`DSView/PXTOOL/pv/api/rpc_dispatcher.cpp`, `get_tool_schemas`).
`tests/fixtures/pxtool-tools.json` is that function's output (made by compiling the function with
nlohmann json and dumping it); `schemas.rs` is generated from the fixture, and
`tests/mcp_tools.rs` compares `tools/list` with it. A schema change is a compatibility change.

Mapping of PXTOOL's `SessionService` calls to `api`, and where PXStudio differs. An "analyzer" is a
decoder; `analyzerId` is the decoder's instance id (PXTOOL's is a pointer printed as a number).

Every tool that runs in a session also takes the optional extra `session_id` (not in the schema, which
must equal PXTOOL's; it is in each description). See design §4.4.

| Tool | PXStudio | Differences from PXTOOL |
| --- | --- | --- |
| `get_devices` | `devices` + `current_device` | Result is the array PXTOOL sends (`structuredContent` has `count`). Fields: `id`, `display_name`, `is_active`; the active device adds `driver_name`, `path`, `is_hardware`, `is_demo`, `is_file`, `work_mode`. No `is_virtual`, `is_hardware_logic`, `is_hardware_dso`, `is_dsl_device`, `is_compat_device`, `usb_speed` (the bridge does not report them). `includeSimulationDevices` is ignored (PXTOOL ignores it too). |
| `get_channels` | `traces` | Array of `index`, `name`, `type` (0 logic, 1 analog, 2 oscilloscope), `enabled`. No `enabled_default`. `missingDevice` when no device is open. |
| `get_capture_status` | `capture_status`, `sample_config`, `decoders`, `glitch_state` | `state` (PXTOOL's number, the same order as `CaptureState`), `progress` 0 to 1, `triggered`, `is_instant`, `have_view_data`, `have_decoded_result`, `is_glitch_filter_active`. Added: `state_name`, `have_data`, `samples`, `sample_rate`, `sample_limit`, `collect_mode`, `repeat_interval`, `decoding`, `captures`. Not reported: `is_saving`, `have_hardware_data`, `is_copy_in_progress`, `is_signal_invert_active`. |
| `start_capture` | `open_device`, `set_work_mode`, `set_trace`, `set_sample_rate`, `set_device_option`, `set_collect_mode`, `set_repeat_interval`, `set_sample_limit`, `start_capture(false)` | PXTOOL's configuration order. `deviceId` opens the device when it is not the open one (PXTOOL created a session). Digital channels listed: those are enabled and every other channel is disabled (as PXTOOL); the work mode goes to Logic first. `digitalSampleRate` to the sample rate; `digitalThresholdVolts` to the `vth` option; `rleEnabled: true` to `rle`; `thresholdPreset`, `operationMode`, `bufferOptions`, `digitalFilter`, `channelMode` to the options `threshold`, `operation_mode`, `buffer_options`, `filter`, `channel_mode` (a choice by id or label; `configNotSupported` when the device has no such option). `timedCaptureMode.durationSeconds` x rate, or `manualCaptureMode.sampleCount`, to the sample limit; `manualCaptureMode` also selects Single (as PXTOOL's `manual`); `repeatIntervalSeconds` to the repeat interval; `captureRatio` to `capture_ratio` (a `warnings` entry when the device has none). `analogSampleRate` is ignored (as PXTOOL). `configNotSupported`, before anything is changed: `glitchFilters`, disk cache and stream buffer settings, `digitalCaptureMode.triggerChannelIndex` (PXTOOL refuses these too, except `glitchFilters`, which it drops without a word). Everything is checked before the first change, so a refusal leaves the device as it was. Result: `started`, `capture_id` (`captures`), `state`, `sample_rate`, `sample_limit`, `warnings` (PXTOOL: the capture id as a bare number). The `instant` parameter of PXTOOL's old simple start is not supported. |
| `stop_capture` | `stop_capture` | Result `{stopped, state, state_name}` (PXTOOL: null). `captureNotStarted` when nothing runs. |
| `wait_capture` | polls `capture_status` every 100 ms | `timeoutSeconds` default 300, then `sessionBusy` (as PXTOOL). `captureNotStarted` when no capture has been started, `deviceError` when it ends in error. A capture that is already over returns at once. Result: the final status (PXTOOL: null). With `Accept: text/event-stream` the answer is a stream (see below). |
| `load_capture` | `create_session(path)` | Always a new session (tab), made the active one; waits until the file is read. Result `{status: "loaded", session_id, path, decoders}`. The file must exist and the path be absolute. PXTOOL loaded into the active session. |
| `save_capture` | `save` | Writes a `.dsl` (PXTOOL: a `.pxc`). Path rules below. `noData` without data. |
| `close_capture` | `stop_capture` if running, then `close_session` | Closes the session (its tab). The last session cannot be closed; it stays and only its capture is stopped (`closed: false`). PXTOOL only stopped the capture. |
| `add_analyzer` | `available_decoders` + `add_decoder` | `analyzerName` may be the id (`uart_c`), the id without `_c` (`uart`) or the name. `settings.options` and `settings.channelMap` / `channel_map` (PXTOOL's older top-level `options` and `channel_map` work too). `stackOnAnalyzerId` works (PXTOOL answers `configNotSupported`). Result is an object `{analyzerId, decoder_id, name, missing_channels, channels, stacked}` (PXTOOL: the id as a JSON string). `decoderNotFound`. |
| `remove_analyzer` | `remove_decoder` | `decoderNotFound` for an unknown id. |
| `list_analyzers` | `available_decoders` | Array of `id`, `name`, `long_name`, `channels` (required), `optional_channels`, `channel_info[{id, name, desc, order, is_optional}]`, as PXTOOL. Extra argument `loaded: true` lists the session's analyzers instead (`analyzerId`, state, channels, options, rows). (Design §5's table maps this tool to `decoders`; PXTOOL's description and code list the available ones.) |
| `get_analyzer_options` | `available_decoders` | `{id, name, channels[{name, desc, idn, required}], options[{id, desc, idn, type, default, values}], inputs, outputs}`. `idn` is the key to use in `channelMap` and `options`. |
| `get_analyzer_results` | `decoders`, `annotations(order: time)` | Array of `start_sample`, `end_sample`, `ann_class`, `texts` (+ `row`), in time order. `startSample`/`endSample` restrict the range, `maxCount` 1 to 10000 (default 1000). Waits up to 30 s for a running decoder, then `sessionBusy`. Paging: extra argument `offset`; `structuredContent` has `total`, `offset`, `returned`, `truncated`, `next_offset`. |
| `export_raw_data_csv` | `export(format: csv)` | `directory` (made when its parent exists). `channel_<n>.csv` per listed digital channel (PXTOOL's names); `analog.csv` for analog channels (one file, not one per channel); `raw_data.csv` with every enabled channel when none is listed (PXTOOL wrote nothing then). `analogDownsampleRatio`, `iso8601Timestamp` ignored. `noData`, `channelNotFound`. |
| `export_raw_data_binary` | `export(format: binary)` | One file `raw_data.bin` in `directory`. |
| `export_data_table_csv` | `set_annotation_format` + `export_protocol` | Only `analyzers[0]` is exported (as PXTOOL); with no `analyzers`, the session's only analyzer, else `invalidRequest`. `radixType` 1 binary, 2 decimal, 3 hex, 4 ascii applies to this export only (the decoder's format is restored). |

## Path rules (decision 3, design §7)

`filepath` and `directory` must be absolute; for a file its parent folder must exist (a `directory` is made
when its parent exists). A file that exists is `invalidRequest` ("file exists") unless the extra argument
`overwrite: true` is passed (not in PXTOOL's schema, so it is in the descriptions). Overwriting writes a
temporary sibling and renames it over the old file, so a failed write keeps the old file. Only the form is checked, not the place. Each path a call writes is noted with
`audit::note`, in full (the audit's arguments summary is cut at 256 bytes).

## The `wait_capture` event stream

When the request's `Accept` contains `text/event-stream`, the response is `200 text/event-stream`, one
`data:` line per event, flushed: a JSON-RPC `notifications/progress` every second (`progressToken` is the
request's `_meta.progressToken`, else its id; `progress` is the elapsed seconds, `message` the capture state
and percentage) and last the JSON-RPC response. PXTOOL used named events (`event: progress`, `event: result`);
PXStudio sends unnamed `message` events as the MCP transport specifies. It goes through `Request::upgrade`
(see `tests/mcp_sse.rs`), so the response also carries `Connection: upgrade` and `Upgrade: sse`. The first
failed write (the client left) cancels the wait within a second.

## Error codes

PXTOOL's `ErrorCode` names, as `PxErrorCode::name()`: a bad argument is `invalidRequest` (schema check
before the handler); no device `missingDevice`; no data `noData`; an unknown decoder `decoderNotFound`; a
channel that is not there `channelNotFound`; what PXTOOL refuses `configNotSupported`.
# PXStudio tools, phase 4 (design §6.1 to 6.3, 6.5, 6.6)
Code: `device.rs`, `trigger.rs`, `sessions.rs`, `view.rs`, `decode.rs`; `shape.rs` has the JSON form of the
model types (they are `JsObject`s, not serde types), enum names and the argument and schema helpers.
Tests: `tests/mcp_studio_tools.rs` (every tool on the demo device: a success, failures, and the read tool
returning what the write tool set). Names are lower-case with underscores; names of enum values are
snake_case (`positive_duty`, `ch0_and_ch1`) and any case is accepted on input. Units are in the field names
(`sample_rate_hz`, `holdoff_ns`, `time_s`); positions come as `sample` and, where the rate is known, `time_s`.
Every tool whose handler runs in a session takes the optional `session_id` (it is in the schema and in the
description). When it is not the active session, the call first makes it the active one, as a click on its
tab does, and that stops the capture of the session that was active. The tools that do not take it:
`list_sessions`, `create_session`, `activate_session`, `list_export_formats`, `get_display_options`,
`set_display_options`.
| Group | Tools | Notes |
| --- | --- | --- |
| Device, channels (4.1) | `list_device_options`, `set_device_option`, `open_device`, `get_channel_config`, `set_channel_config`, `get_sample_config`, `set_sample_config`, `set_collect_mode`, `set_demo_pattern` | Two read tools beyond design §6.1 (`get_channel_config`, `get_sample_config`): without them a write could not be read back. `set_device_option` takes a boolean, a number, or a choice's id or label by the option's kind. `set_channel_config` covers the trace (`name`, `enabled`, `color`) and the vertical settings (`vdiv_mv`, `offset`, `coupling`, `factor`). `set_sample_config` applies work mode, rate, limit, timebase in that order. `open_device` closes the device that was open in the session. |
| Trigger, glitch filter (4.2) | `get_trigger`, `set_logic_trigger`, `set_dso_trigger`, `get_glitch_filter`, `apply_glitch_filter`, `clear_glitch_filter` | The setters change only the fields passed. The demo has no advanced or serial trigger (`configNotSupported`). DSO trigger `level` is in millivolts. `apply_glitch_filter` rewrites the captured data (`clear_glitch_filter` restores it). |
| Sessions, files (4.3) | `list_sessions`, `create_session`, `activate_session`, `load_config`, `store_config`, `default_config`, `list_export_formats`, `export_data` | `create_session` makes a new tab (demo, or a .dsl by `path`) and activates it. `export_data` runs as a job (answer `{job_id}`, or the result with `wait: true`) and writes through a temp sibling like the PXTOOL exports, with the path rules above and `overwrite`. `default_config` drops the decoders you added. |
| Measurements, cursors, view (4.4) | `get_measurements`, `get_dso_measurements`, `dso_auto_set`, `add_cursor`, `move_cursor`, `remove_cursor`, `clear_cursors`, `add_y_cursor`, `move_y_cursor`, `remove_y_cursor`, `clear_y_cursors`, `set_measure_point`, `clear_measure_point`, `get_view`, `zoom`, `zoom_fit`, `show_region`, `set_scale_offset` | The view tools move the waveform the user sees (stated in their descriptions). They return the view: width, scale, offset, cursors with `time_s`. `clear_measure_point` is its own tool. `show_region` leaves a margin around the region. `dso_auto_set` needs a running capture. |
| Decoders, search, functions, display (4.5) | `update_analyzer`, `add_stacked_analyzer`, `update_stacked_analyzer`, `remove_stacked_analyzer`, `set_decode_range`, `set_annotation_format`, `get_analyzer_state`, `wait_analyzers`, `search_annotations`, `export_protocol`, `search_pattern`, `get_functions`, `set_math`, `set_fft`, `set_xy`, `get_display_options`, `set_display_options` | `get_analyzer_state` is an extra read tool (range, annotation format and stack, which `list_analyzers` does not show). `search_pattern` has one mode for the next or previous match and `all: true` for the list. `set_math` takes `sources: [a, b]`. The demo device opens with default decoders (I2C with an EEPROM layer, UART), so a fresh session already has analyzers. |
## Side effects
Setters change the live session and the UI follows. `open_device`, `create_session`, `activate_session` and
`session_id` can switch the active session (stopping the capture of the one left). `set_sample_config`
with a new work mode changes the channels. `default_config` and `load_config` rewrite the session
configuration. View, cursor and measure-point tools move what the user sees. Every file write is noted in
the log with its full path.

# Log tools and prompts (phase 7)
Code: `src/log/query.rs` (reading, filters, paging, summary, file list), `src/log/classify.rs` (templates and groups),
`src/mcp/tools/logs.rs` (the six tools), `src/mcp/prompts.rs` (`prompts/list`, `prompts/get`). No tool here needs a
device or a session, so none takes `session_id`.
| Tool | Notes |
| --- | --- |
| `list_log_files` | Newest first. `count` and the times come from a scan cached per file by modification time and size; `end` of the current file is now. |
| `query_log` | `limit` 1 to 1000 (default 100). `cursor` is a byte offset in a file (an index into the buffer in memory), `next_cursor` is `null` after the last page. `min_level` means "at least this serious". `module` is an exact match, `contains` is case-insensitive over the message and text fields. `source_of_data` is `file` or `memory`. |
| `log_summary` | Counts per level and `source`, first and last time, the latest 20 errors and warnings (`recent_problems`, newest first). |
| `group_log_errors` | Default `min_level` warning, `limit` 50 (max 500), `total` groups and `truncated`. |
| `log_around` | By `time` (default 5 s each side) or by `session` + `capture_index` (window is the capture, margins default 0; a capture without `capture ended` runs to the end of the log). `before_s`/`after_s` at most 60. Warning and error records have `flagged: true`; `errors`, `warnings`, `total` count the whole window, `records` are cut at `limit`. `noData` when the log has no such capture. `capture_index` is the `capture_id` that `start_capture` returns. |
| `compare_log_runs` | `only_in_a`, `only_in_b`, `in_both` (with `count_a`, `count_b`), each with `total`, `truncated`, `groups`. |
Differences from design §6.8: `log_around` has no `tool_call_id` (MCP calls carry no id in the log; `time` or `session`
+ `capture_index` find the same place). When saving to the file is off, the current log is read from the memory
buffer, also when it is named in `file`; the buffer holds the last 5000 records at the log level that is set.
A group's key is the module and the template, not the template alone (see the open point below).
Placeholders of a template: `<id>` UUID, `<path>` a quoted path (starting with `/`, `\`, `~`, `./`, `../` or a drive),
`<hex>` `0x` numbers, `<n>` other numbers with their fraction (`12.5ms` is `<n>ms`; digits inside identifiers are
numbers too: `ch0` is `ch<n>`).
Prompts: `check_signal_quality` (optional `channels`), `check_protocol_errors` (required `analyzer_id`; PXStudio
asks for it because the prompt is for one decoder, `list_analyzers` with `loaded: true` shows the ids),
`analyze_last_run_errors`. A missing or empty required argument, a non-string argument and an unknown name are
JSON-RPC `-32602`. The prompts name tools of the analysis phases that are built elsewhere: `analyze_signal`,
`find_glitches`, `find_jitter`, `analyze_protocol`, `locate` (design §6.7), `get_analyzer_results`,
`list_analyzers`, `get_capture_status` (phase 2).
## Open point: sentence-like `module` values
`log::record::split_prefix` takes the text before the first colon as the `module` when it is lowercase letters,
underscores and spaces only and at most 40 characters. A core line such as `got decoder info: 3` becomes
module `got decoder info`, message `3`. Effects:
- `query_log` `module` filter: the value set is not a short list of components, so a filter by module finds a
  message's first words rather than a component, and `source`/`contains` are the useful filters. The text is not
  lost (module + msg together), but a `contains` search for the first words does not match the `msg`.
- `group_log_errors`: grouping by the message alone would merge unrelated events (`got decoder info: 3` and
  `got channel info: 3` are both `<n>`). The groups therefore include the module in the key; the result is correct
  and the `module` field shows the lead words. Real prefixes (`dslogic`, `lib_main`) are unaffected.
- Only lines that begin in lowercase are hit: `Failed to ...:`, `can't ...:` and `SigSession::...` have no module.
Suggestion (not done: `record.rs` is phase 1 code and the call is the owner's): keep a module only when it is one
word (`[a-z_]+`, no spaces), and leave sentence-like prefixes in `msg`. Then `module` is a short list of
components, `contains` finds the lead words, and the module no longer needs to be part of the group key.
## Data reading tools (`data.rs`, design §6.4)
`read_edges`, `read_samples`, `count_edges`: read-only, they take `session_id`. An edge is the sample
where the level changes; sample 0 is never one. Ranges are inclusive and default to the whole capture;
a range outside it is `invalidRequest`, no capture `noData`, an unknown or disabled channel
`channelNotFound`, a running capture `captureInProgress`. `read_edges`: `limit` 1 to 10000 (default 1000),
result `edges[{sample, time_s, level}]`, `returned`, `total` (edges in the whole range), `truncated`,
`next_start_sample`. `read_samples`: `channels`, `max_points` 1 to 4096 (default 1024); a logic channel
gives `runs[{start_sample, time_s, level}]` with the same cursor, an oscilloscope or analog channel gives
`points[{start_sample, min, max, avg}]`, `samples_per_point`, `unit` (`mV` for an oscilloscope).
`count_edges`: `rising`, `falling`, `total`. How the bridge reads: `src/analysis/README.md`.
## Analysis tools (`analysis.rs`, design §6.7)
`analyze_signal`, `find_glitches`, `find_stalls`, `find_jitter`, `measure_delay`, `check_setup_hold`,
`estimate_baud_rate` (scans of logic channels), `analyze_protocol` (annotations), `analyze_dso`
(oscilloscope points), `locate` (the UI's view), `get_job`, `cancel_job`. All but the last two take
`session_id`. The scans take `start_sample`, `end_sample` (default the whole capture), `limit` (1 to 2000,
default 200: the longest result list; the lists have `total` and `truncated`) and `background`. Positions
are `sample` and `time_s`; durations are in seconds, thresholds in nanoseconds. Errors: no capture `noData`,
an unknown or disabled channel `channelNotFound`, a range outside the capture `invalidRequest`, a running
capture `captureInProgress`, a decoder that has not finished `sessionBusy`.
A scan reads through `api::logic_runs` in chunks (see `src/analysis/README.md`). One whose range has more
than about 50 million edges, or that has `background: true`, answers `{job_id, state: "running",
estimated_edges}` and runs on a thread of its own; the others run in line on a scan thread, since the
request's worker is inside an executor and a scan blocks on the core. The result of a job is the result the
same call would have returned. At most 4 jobs run at once (the fifth call is `sessionBusy`); a finished job
is kept for 10 minutes. `locate` shows a single sample with 32 samples on each side (the view needs a region
of two samples at least). `analyze_dso` computes the spectrum itself (see `src/analysis/README.md`).
`tests/mcp_analysis.rs` sets `analysis::TEST_CHUNK`, `TEST_CHUNK_PAUSE_MS` and `TEST_JOB_EDGES`
to make a demo capture slow enough to cancel; nothing else touches them.
## `export_data` is a job (task 6.1)
Done at the merge: `run_job("export_data", wait, ...)`; the export is one core call and cannot be interrupted, so `cancel_job` marks the job cancelled and a file being written may still be completed.
