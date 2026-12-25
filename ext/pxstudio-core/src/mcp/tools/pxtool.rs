//! The 17 PXTOOL-compatible tools: PXTOOL's names and `inputSchema`s
//! (`schemas.rs`), PXTOOL's order, and descriptions that say what PXStudio
//! does differently.
use super::{Tool, analyzers, capture, files, schemas};
/// Added to the description of every tool that runs in a session.
const SESSION: &str = " Optional extra argument `session_id` (integer): the session to run in. When it is not the active session, PXStudio makes it the active one first, as a click on its tab does, which stops the capture of the session that was active.";
/// Added to the description of every tool that writes a file.
const OVERWRITE: &str = " The path must be absolute and its parent folder must exist. An existing file is an error unless the extra argument `overwrite` is true.";
fn description(text: &str, notes: &[&str]) -> &'static str {
    let mut s = text.to_string();
    for n in notes {
        s.push_str(n);
    }
    Box::leak(s.into_boxed_str())
}
pub fn tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "get_devices",
            description: description(
                "List connected devices. Call this first to discover available devices and their IDs before starting a capture. Each entry has `id`, `display_name` and `is_active`; the active device also has `driver_name`, `path`, `is_hardware`, `is_demo`, `is_file` and `work_mode`. `includeSimulationDevices` is accepted and ignored: the demo device is always listed.",
                &[],
            ),
            schema: schemas::get_devices,
            session: false,
            handler: capture::get_devices,
        },
        Tool {
            name: "start_capture",
            description: description(
                "Start a new capture in the active session. Typical workflow: 1) get_devices to find the device ID, 2) add_analyzer to add decoders (before the capture, so they decode when it ends), 3) start_capture with `deviceId` and the configuration, 4) wait_capture, 5) get_analyzer_results. A `deviceId` that is not the open device is opened first (in this session). `manualCaptureMode` selects the Single collect mode; `repeatIntervalSeconds` sets the repeat interval. Not supported (error `configNotSupported`, as in PXTOOL): glitchFilters, disk cache and stream buffer settings, a trigger (digitalCaptureMode.triggerChannelIndex). A `captureRatio` the device cannot take is reported in `warnings`. The result has `capture_id`.",
                &[SESSION],
            ),
            schema: schemas::start_capture,
            session: true,
            handler: capture::start_capture,
        },
        Tool {
            name: "stop_capture",
            description: description("Stop the active capture. Use this to abort a capture that is in progress.", &[SESSION]),
            schema: schemas::stop_capture,
            session: true,
            handler: capture::stop_capture,
        },
        Tool {
            name: "wait_capture",
            description: description(
                "Wait for the current capture to complete. This call blocks until the capture finishes or `timeoutSeconds` (default 300) passes, then fails with `sessionBusy`. When the client accepts `text/event-stream`, the answer is an event stream: a `notifications/progress` event every second, then the result. The result is the capture's final status (`state`, `have_data`, `samples`, `sample_rate`).",
                &[SESSION],
            ),
            schema: schemas::wait_capture,
            session: true,
            handler: capture::wait_capture,
        },
        Tool {
            name: "load_capture",
            description: description(
                "Load a capture from a .dsl file into a new session (a new tab) and make it the active session. Its decoders come back too. The path must be absolute and the file must exist. The result has the new `session_id`.",
                &[],
            ),
            schema: schemas::load_capture,
            session: false,
            handler: files::load_capture,
        },
        Tool {
            name: "save_capture",
            description: description("Save the current capture (data and decoders) to a .dsl file. Requires captured data.", &[OVERWRITE, SESSION]),
            schema: schemas::save_capture,
            session: true,
            handler: files::save_capture,
        },
        Tool {
            name: "close_capture",
            description: description(
                "Stop the capture if one runs, and close the session (its tab) to free its resources. The last session cannot be closed: it stays open (`closed` is false) and only its capture is stopped.",
                &[SESSION],
            ),
            schema: schemas::close_capture,
            session: true,
            handler: files::close_capture,
        },
        Tool {
            name: "add_analyzer",
            description: description(
                "Add a protocol analyzer/decoder. `analyzerName` is a decoder id (`uart_c`), the id without `_c` (`uart`) or its name. `settings` has `options` (option id to value) and `channelMap` (decoder channel id to channel index, e.g. {\"rx\": 5}); use get_analyzer_options for the ids. `stackOnAnalyzerId` stacks the decoder on an existing analyzer (supported, unlike PXTOOL); the result's `analyzerId` is then the parent's. The result has `analyzerId`, `missing_channels` and `channels`.",
                &[SESSION],
            ),
            schema: schemas::add_analyzer,
            session: true,
            handler: analyzers::add_analyzer,
        },
        Tool {
            name: "remove_analyzer",
            description: description("Remove a protocol analyzer. Use the analyzerId returned by add_analyzer.", &[SESSION]),
            schema: schemas::remove_analyzer,
            session: true,
            handler: analyzers::remove_analyzer,
        },
        Tool {
            name: "list_analyzers",
            description: description(
                "List all available protocol analyzers/decoders: id, name, long_name, channel counts and `channel_info`. Use get_analyzer_options for the options of one. With the extra argument `loaded: true`, list instead the analyzers added to the session (`analyzerId`, state, channels, options, rows).",
                &[SESSION],
            ),
            schema: schemas::list_analyzers,
            session: true,
            handler: analyzers::list_analyzers,
        },
        Tool {
            name: "get_analyzer_options",
            description: description(
                "Get the channel and option requirements of a protocol analyzer: channels (`idn` is the key of `channelMap`, `required`) and options (`idn` is the key of `options`, `type`, `default`, `values`). Use this before add_analyzer.",
                &[],
            ),
            schema: schemas::get_analyzer_options,
            session: false,
            handler: analyzers::get_analyzer_options,
        },
        Tool {
            name: "export_raw_data_csv",
            description: description(
                "Export raw capture data as CSV files into `directory` (made if its parent exists). One file `channel_<n>.csv` per listed digital channel, `analog.csv` for the analog channels, or `raw_data.csv` with every enabled channel when none is listed. Requires captured data. `analogDownsampleRatio` and `iso8601Timestamp` are accepted and ignored.",
                &[OVERWRITE, SESSION],
            ),
            schema: schemas::export_raw_data_csv,
            session: true,
            handler: files::export_raw_data_csv,
        },
        Tool {
            name: "export_raw_data_binary",
            description: description(
                "Export raw capture data as one binary file `raw_data.bin` in `directory` (made if its parent exists), holding the listed channels or every enabled one. Requires captured data. `analogDownsampleRatio` is accepted and ignored.",
                &[OVERWRITE, SESSION],
            ),
            schema: schemas::export_raw_data_binary,
            session: true,
            handler: files::export_raw_data_binary,
        },
        Tool {
            name: "export_data_table_csv",
            description: description(
                "Export an analyzer's results as a CSV data table. Only the first entry of `analyzers` is exported; without it, the session's only analyzer. `radixType` (1 binary, 2 decimal, 3 hex, 4 ascii) applies to this export only. `iso8601Timestamp` is accepted and ignored.",
                &[OVERWRITE, SESSION],
            ),
            schema: schemas::export_data_table_csv,
            session: true,
            handler: files::export_data_table_csv,
        },
        Tool {
            name: "get_capture_status",
            description: description(
                "Get the capture status and progress. `state` is PXTOOL's number (0 empty, 1 starting, 2 recording, 3 stopping, 4 stopped, 5 paused, 6 error) and `state_name` its name; also `progress` (0 to 1), `triggered`, `have_view_data`, `have_decoded_result`, `samples`, `sample_rate`, `sample_limit`, `collect_mode` (0 single, 1 repeat, 2 loop).",
                &[SESSION],
            ),
            schema: schemas::get_capture_status,
            session: true,
            handler: capture::get_capture_status,
        },
        Tool {
            name: "get_channels",
            description: description(
                "Get the list of channels of the open device: `index`, `name`, `type` (0 logic, 1 analog, 2 oscilloscope) and `enabled`. Call this to discover channel indices before configuring start_capture.",
                &[SESSION],
            ),
            schema: schemas::get_channels,
            session: true,
            handler: capture::get_channels,
        },
        Tool {
            name: "get_analyzer_results",
            description: description(
                "Get the decoded annotations of an analyzer, in time order: `start_sample`, `end_sample`, `ann_class`, `texts` and `row`. Waits up to 30 seconds for a decoder that is still running. `maxCount` is 1 to 10000 (default 1000). To page, pass the extra argument `offset` (annotations to skip); `structuredContent` has `total`, `returned`, `truncated` and `next_offset`.",
                &[SESSION],
            ),
            schema: schemas::get_analyzer_results,
            session: true,
            handler: analyzers::get_analyzer_results,
        },
    ]
}
