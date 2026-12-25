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
`overwrite: true` is passed (not in PXTOOL's schema, so it is in the descriptions). Overwriting removes the
old file first. Only the form is checked, not the place. Each path a call writes is noted with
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
