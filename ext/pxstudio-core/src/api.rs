//! The session as async Rust: each call runs on the core thread
//! ([`crate::core::call`]) and converts the bridge's raw structs to the
//! [`crate::model`] types. Executor-agnostic and free of NSH's runtime, so
//! `cargo test` drives the same code the exports use.

use std::collections::BTreeMap;

use futures_util::{FutureExt, StreamExt, future};
use nsh_core::JsonValue;

use crate::{
    core::{self, CoreEvent},
    error::{PxError, PxErrorCode},
    ffi::ffi,
    log_op,
    model::*,
    ycursor,
};

fn cxx<T>(r: Result<T, cxx::Exception>) -> Result<T, PxError> {
    r.map_err(PxError::from)
}

// ---- devices ----

/// The devices libsigrok lists.
pub async fn devices() -> Result<Vec<DeviceInfo>, PxError> {
    core::call(|| ffi::device_list().into_iter().map(Into::into).collect()).await
}

/// The open device, if any.
pub async fn current_device() -> Result<Option<CurrentDevice>, PxError> {
    core::call(|| {
        let d = ffi::current_device();
        (!d.id.is_empty()).then(|| d.into())
    })
    .await
}

/// Opens device `id` (from [`devices`]).
pub async fn open_device(id: String) -> Result<(), PxError> {
    let device = id.clone();
    let r = core::try_call(move || cxx(ffi::open_device(&id))).await;
    log_op!("open_device", r, "device" => device);
    r
}

/// Opens a data file as the session's device and reads it (an instant
/// capture); restores the decoders saved in it.
pub async fn open_file(path: String) -> Result<Vec<DecoderLoadResult>, PxError> {
    let file = path.clone();
    let r = core::try_call(move || cxx(ffi::open_file(&path)).map(|r| r.into_iter().map(Into::into).collect()))
        .await;
    log_op!("open_file", r, "path" => file);
    r
}

/// Writes the session's configuration (device, options, channels, trigger,
/// decoders) to a `.dsc` file.
pub async fn store_config(path: String) -> Result<(), PxError> {
    let file = path.clone();
    let r = core::try_call(move || cxx(ffi::store_config(&path))).await;
    log_op!("store_config", r, "path" => file);
    r
}

/// Applies a `.dsc` file to the session. Typed errors for a missing or bad
/// file, a version below 2 and another device or mode; parts that do not fit
/// are reported in the result.
pub async fn load_config(path: String) -> Result<ConfigLoadResult, PxError> {
    let file = path.clone();
    let r = core::try_call(move || cxx(ffi::load_config(&path)).map(Into::into)).await;
    log_op!("load_config", r, "path" => file);
    r
}

/// The driver's default configuration: its shipped profile, or a reset of
/// decoders, channels and the logic trigger.
pub async fn default_config() -> Result<ConfigLoadResult, PxError> {
    let r = core::try_call(|| cxx(ffi::default_config()).map(Into::into)).await;
    log_op!("default_config", r);
    r
}

// ---- sessions ----

/// The app's sessions, in tab order.
pub async fn sessions() -> Result<Vec<SessionInfo>, PxError> {
    core::call(|| ffi::session_list().into_iter().map(Into::into).collect()).await
}

/// Creates a session and makes it the active one: on the demo device (empty
/// `path`) or on a data file, whose decoders come back too. Nothing is
/// created when it fails.
pub async fn create_session(path: String) -> Result<(i32, Vec<DecoderLoadResult>), PxError> {
    let file = path.clone();
    let r = core::try_call(move || {
        cxx(ffi::session_create(&path)).map(|r| (r.id, r.decoders.into_iter().map(Into::into).collect()))
    })
    .await;
    log_op!("create_session", r, "path" => file, "session" => r.as_ref().ok().map(|s| s.0));
    r
}

/// Makes session `id` the active one; the outgoing session's capture stops.
pub async fn activate_session(id: i32) -> Result<(), PxError> {
    let r = core::try_call(move || cxx(ffi::session_activate(id))).await;
    log_op!("activate_session", r, "session" => id);
    r
}

/// Closes session `id`; the last one stays.
pub async fn close_session(id: i32) -> Result<(), PxError> {
    let r = core::try_call(move || cxx(ffi::session_close(id))).await;
    log_op!("close_session", r, "session" => id);
    r
}

// ---- capture ----

pub async fn capture_status() -> Result<CaptureStatus, PxError> {
    core::call(|| ffi::capture_status().into()).await
}

/// Starts a capture. `capture started` is logged before the core is asked, so
/// it is first even when an instant capture ends at once; a start that fails
/// ends it with the reason `error`.
pub async fn start_capture(instant: bool) -> Result<(), PxError> {
    let session = match sessions().await {
        Ok(list) => list.iter().find(|s| s.active).map(|s| i64::from(s.id)).unwrap_or(0),
        Err(_) => 0,
    };
    crate::log::capture::started(session, instant);
    let r = core::try_call(move || cxx(ffi::start_capture(instant))).await;
    if r.is_err() {
        crate::log::capture::failed();
    }
    log_op!("start_capture", r, "instant" => instant, "session" => session);
    r
}

pub async fn stop_capture() -> Result<(), PxError> {
    crate::log::capture::stop_requested();
    let r = core::try_call(|| cxx(ffi::stop_capture())).await;
    log_op!("stop_capture", r);
    r
}

/// Waits for the running capture to end; its final status.
pub async fn wait_for_capture(timeout_ms: u64) -> Result<CaptureStatus, PxError> {
    wait_until(capture_status, |s: &CaptureStatus| !s.state.is_running(), timeout_ms).await
}

/// Waits until `done` holds of what `read` reads, reading again after each
/// core event and every 100 ms (decoders start on a later turn of the
/// core's loop, and not every end sends an event).
async fn wait_until<T, F, Fut>(read: F, done: impl Fn(&T) -> bool, timeout_ms: u64) -> Result<T, PxError>
where
    F: Fn() -> Fut,
    Fut: std::future::Future<Output = Result<T, PxError>>,
{
    let mut events = core::subscribe();
    let started = std::time::Instant::now();
    loop {
        let value = read().await?;
        if done(&value) {
            return Ok(value);
        }
        if started.elapsed().as_millis() as u64 > timeout_ms {
            return Err(PxError::new(PxErrorCode::SessionBusy, "timed out waiting for the core"));
        }
        let next = events.next().map(|_: Option<CoreEvent>| ());
        future::select(Box::pin(next), Box::pin(core::delay(100))).await;
        while events.try_recv().is_ok() {}
    }
}

pub async fn sample_config() -> Result<SampleConfig, PxError> {
    core::call(|| ffi::sample_config().into()).await
}

pub async fn set_sample_rate(rate: u64) -> Result<(), PxError> {
    let r = core::try_call(move || cxx(ffi::set_sample_rate(rate))).await;
    log_op!("set_sample_rate", r, "hz" => rate);
    r
}

pub async fn set_sample_limit(limit: u64) -> Result<(), PxError> {
    let r = core::try_call(move || cxx(ffi::set_sample_limit(limit))).await;
    log_op!("set_sample_limit", r, "samples" => limit);
    r
}

pub async fn set_work_mode(mode: WorkMode) -> Result<(), PxError> {
    let name = format!("{mode:?}");
    let r = core::try_call(move || cxx(ffi::set_work_mode(mode.raw()))).await;
    log_op!("set_work_mode", r, "mode" => name);
    r
}

pub async fn set_timebase(ns: u64) -> Result<(), PxError> {
    core::try_call(move || cxx(ffi::set_timebase(ns))).await
}
pub async fn set_collect_mode(mode: CollectMode) -> Result<(), PxError> {
    let name = format!("{mode:?}");
    let r = core::try_call(move || cxx(ffi::set_collect_mode(mode.raw()))).await;
    log_op!("set_collect_mode", r, "mode" => name);
    r
}
pub async fn set_repeat_interval(seconds: f64) -> Result<(), PxError> {
    core::try_call(move || cxx(ffi::set_repeat_interval(seconds))).await
}
pub async fn set_demo_pattern(pattern: String) -> Result<(), PxError> {
    core::try_call(move || cxx(ffi::set_demo_pattern(&pattern))).await
}

// ---- channel configuration ----

/// The vertical settings of every oscilloscope or analog channel; empty in
/// logic mode.
pub async fn channel_configs() -> Result<Vec<ChannelConfig>, PxError> {
    core::call(|| ffi::channel_configs().into_iter().map(Into::into).collect()).await
}

/// Changes channel `index`'s vertical settings.
pub async fn set_channel_config(index: i32, patch: ChannelConfigPatch) -> Result<(), PxError> {
    let a = patch.to_args()?;
    core::try_call(move || {
        cxx(ffi::set_channel_config(
            index,
            a.vdiv.is_some(),
            a.vdiv.unwrap_or(0),
            a.offset.is_some(),
            a.offset.unwrap_or(0),
            a.coupling.is_some(),
            a.coupling.unwrap_or(0),
            a.factor.is_some(),
            a.factor.unwrap_or(0),
        ))
    })
    .await
}

/// The oscilloscope's automatic measurements; on the core thread.
pub fn read_dso_measurements() -> Vec<DsoMeasurement> {
    ffi::dso_measurements().into_iter().filter_map(DsoMeasurement::from_raw).collect()
}

/// The oscilloscope's automatic measurements of each enabled channel; empty outside oscilloscope mode.
pub async fn dso_measurements() -> Result<Vec<DsoMeasurement>, PxError> {
    core::call(read_dso_measurements).await
}

/// Starts the oscilloscope's auto set on `channel`.
pub async fn dso_auto_set(channel: i32) -> Result<(), PxError> {
    core::try_call(move || cxx(ffi::dso_auto_set(channel))).await
}

// ---- traces ----

pub async fn traces() -> Result<Vec<TraceInfo>, PxError> {
    core::call(|| ffi::traces().into_iter().map(Into::into).collect()).await
}

/// Applies `patch` to channel `index`.
pub async fn set_trace(index: i32, patch: TracePatch) -> Result<(), PxError> {
    let color = patch.color.as_deref().map(parse_color).transpose()?;
    core::try_call(move || {
        if let Some(enabled) = patch.enabled {
            cxx(ffi::set_trace_enabled(index, enabled))?;
        }
        if let Some(name) = &patch.name {
            cxx(ffi::set_trace_name(index, name))?;
        }
        if let Some(color) = color {
            cxx(ffi::set_trace_color(index, color))?;
        }
        Ok(())
    })
    .await
}

// ---- view state ----

pub async fn view_state() -> Result<ViewState, PxError> {
    core::call(|| ffi::view_state().into()).await
}

/// Changes the view on the core thread; the new view state.
async fn change_view(
    f: impl FnOnce() -> Result<(), cxx::Exception> + Send + 'static,
) -> Result<ViewState, PxError> {
    core::try_call(move || {
        cxx(f())?;
        Ok(ffi::view_state().into())
    })
    .await
}

/// The waveform's width in pixels (the UI reports it).
pub async fn set_view_width(width: i32) -> Result<ViewState, PxError> {
    change_view(move || {
        ffi::set_view_width(width);
        Ok(())
    })
    .await
}

/// Zooms by `steps` (positive: in) around pixel `anchor` (centre: `None`).
pub async fn zoom(steps: f64, anchor: Option<i32>) -> Result<ViewState, PxError> {
    if !steps.is_finite() {
        return Err(PxError::invalid("`steps` must be a number"));
    }
    change_view(move || {
        ffi::view_zoom(steps, anchor.unwrap_or(-1));
        Ok(())
    })
    .await
}

/// Fits the whole capture into the width.
pub async fn zoom_fit() -> Result<ViewState, PxError> {
    change_view(|| {
        ffi::view_fit();
        Ok(())
    })
    .await
}

/// Shows samples `start..=end`.
pub async fn show_region(start: u64, end: u64) -> Result<ViewState, PxError> {
    change_view(move || ffi::view_show_region(start, end)).await
}

/// Sets the scale (seconds per pixel) and left edge (pixels).
pub async fn set_scale_offset(scale: f64, offset: i64) -> Result<ViewState, PxError> {
    change_view(move || ffi::view_set_scale_offset(scale, offset)).await
}

pub async fn move_cursor(key: u64, sample: u64) -> Result<ViewState, PxError> {
    change_view(move || ffi::move_cursor(key, sample)).await
}

pub async fn remove_cursor(key: u64) -> Result<ViewState, PxError> {
    change_view(move || ffi::remove_cursor(key)).await
}

pub async fn clear_cursors() -> Result<ViewState, PxError> {
    change_view(|| {
        ffi::clear_cursors();
        Ok(())
    })
    .await
}

/// Measures pulses on `channel` at `sample`.
pub async fn set_measure_point(channel: i32, sample: u64) -> Result<ViewState, PxError> {
    change_view(move || ffi::set_measure_point(channel, sample)).await
}

pub async fn clear_measure_point() -> Result<ViewState, PxError> {
    change_view(|| {
        ffi::clear_measure_point();
        Ok(())
    })
    .await
}

pub async fn add_cursor(sample: u64) -> Result<u64, PxError> {
    core::try_call(move || cxx(ffi::add_cursor(sample))).await
}

// ---- Y (voltage) cursors ----

/// Adds a Y cursor on analog or oscilloscope channel `channel` at `volts`; its key.
pub async fn add_y_cursor(channel: i32, volts: f64) -> Result<u64, PxError> {
    if !volts.is_finite() {
        return Err(PxError::invalid("`volts` must be a number"));
    }
    core::try_call(move || {
        let kind = ffi::traces()
            .iter()
            .find(|t| t.index == channel && t.enabled && TraceKind::from_raw(t.kind) != TraceKind::Logic)
            .map(|t| t.kind);
        let Some(kind) = kind else {
            return Err(PxError::invalid(format!("channel {channel} is not an enabled analog or oscilloscope channel")));
        };
        let key = ycursor::add(channel, kind, volts);
        ycursor::notify();
        Ok(key)
    })
    .await
}

/// Moves Y cursor `key` to `volts`.
pub async fn move_y_cursor(key: u64, volts: f64) -> Result<ViewState, PxError> {
    if !volts.is_finite() {
        return Err(PxError::invalid("`volts` must be a number"));
    }
    core::try_call(move || {
        if !ycursor::move_to(key, volts) {
            return Err(PxError::invalid(format!("there is no Y cursor {key}")));
        }
        ycursor::notify();
        Ok(ffi::view_state().into())
    })
    .await
}

/// Removes Y cursor `key`.
pub async fn remove_y_cursor(key: u64) -> Result<ViewState, PxError> {
    core::try_call(move || {
        if !ycursor::remove(key) {
            return Err(PxError::invalid(format!("there is no Y cursor {key}")));
        }
        ycursor::notify();
        Ok(ffi::view_state().into())
    })
    .await
}

/// Removes every Y cursor.
pub async fn clear_y_cursors() -> Result<ViewState, PxError> {
    core::try_call(|| {
        if ycursor::clear() {
            ycursor::notify();
        }
        Ok(ffi::view_state().into())
    })
    .await
}

pub async fn measurements() -> Result<Vec<Measurement>, PxError> {
    core::call(|| ffi::measurements().into_iter().map(Into::into).collect()).await
}

/// The pulse of logic channel `channel` around `sample` (the hover readout); keeps no state.
pub async fn pulse_at(channel: i32, sample: u64) -> Result<crate::model::Pulse, PxError> {
    core::call(move || ffi::pulse_at(channel, sample).into()).await
}
/// Rising and falling edges of logic channel `channel` between two samples (either order).
pub async fn count_edges(channel: i32, start: u64, end: u64) -> Result<EdgeCount, PxError> {
    core::try_call(move || cxx(ffi::count_edges(channel, start, end)).map(Into::into)).await
}
/// The runs of logic channel `channel` in `start..=end` (at most `max_runs`, 1M).
pub async fn logic_runs(channel: i32, start: u64, end: u64, max_runs: u64) -> Result<crate::analysis::data::LogicRuns, PxError> {
    core::try_call(move || cxx(ffi::logic_runs(channel, start, end, max_runs)).map(Into::into)).await
}
/// An analog or oscilloscope channel over `start..=end` in at most `max_points` blocks (1M).
pub async fn analog_block(channel: i32, start: u64, end: u64, max_points: u64) -> Result<crate::analysis::data::AnalogBlock, PxError> {
    core::try_call(move || cxx(ffi::analog_block(channel, start, end, max_points)).map(Into::into)).await
}
// ---- log ----

/// The log level and file settings, and the file's state. Needs no core.
pub async fn log_options() -> Result<LogOptions, PxError> {
    Ok(LogOptions::read())
}

/// Sets what is logged and whether it is written to the log file. Rejects a
/// level outside 0 to 5 with `invalidRequest` and changes nothing.
pub async fn set_log_options(settings: LogSettings) -> Result<(), PxError> {
    if !(0..=5).contains(&settings.level) {
        return Err(PxError::invalid(format!(
            "the log level is 0 to 5 (none, error, warning, info, debug, detail), not {}",
            settings.level
        )));
    }
    // The log's own level first: the core's "Set log level" line is logged
    // at the new level and must pass it.
    crate::log::set_options(settings.level, settings.save_to_file);
    core::try_call(move || cxx(ffi::set_log_level(settings.level))).await
}
/// Empties this start's log file and writes its first line again.
pub async fn clear_log_file() -> Result<(), PxError> {
    crate::log::clear_file();
    Ok(())
}
/// Opens the folder of the log files with the system's program for it.
/// Rejects with `invalidState` when the folder does not exist or the system
/// has no program to run.
pub async fn open_log_file() -> Result<(), PxError> {
    let dir = crate::log::dir();
    if !dir.is_dir() {
        return Err(PxError::new(PxErrorCode::InvalidState, "there is no log folder yet"));
    }
    open_with_system(&dir.to_string_lossy())
}

fn open_with_system(path: &str) -> Result<(), PxError> {
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(target_os = "windows")]
    let mut command = std::process::Command::new("explorer");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut command = std::process::Command::new("xdg-open");
    command
        .arg(path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(drop)
        .map_err(|e| PxError::new(PxErrorCode::InvalidState, format!("the log folder cannot be opened: {e}")))
}

// ---- display options ----

/// The display options the core acts on.
pub async fn display_options() -> Result<DisplayOptions, PxError> {
    core::call(|| ffi::display_options().into()).await
}

/// Sets the display options; they apply from the next event they concern.
pub async fn set_display_options(options: DisplayOptions) -> Result<(), PxError> {
    core::call(move || ffi::set_display_options(options.auto_scroll, options.trig_pos_middle, options.used_abort_data)).await
}

// ---- decoders ----

pub async fn available_decoders() -> Result<Vec<DecoderInfo>, PxError> {
    core::call(|| ffi::available_decoders().into_iter().map(Into::into).collect()).await
}

/// Adds a decoder; its instance id. It decodes the data there is (and
/// every capture after).
pub async fn add_decoder(spec: DecoderSpec) -> Result<String, PxError> {
    let decoder = spec.id.clone();
    let r = core::try_call(move || {
        cxx(ffi::add_decoder(
            &spec.id,
            spec.option_pairs(),
            spec.channel_bindings(),
            spec.label.as_deref().unwrap_or(""),
            spec.stack_on.as_deref().unwrap_or(""),
        ))
    })
    .await;
    log_op!("add_decoder", r, "decoder" => decoder, "instance" => r.as_ref().ok());
    r
}

/// Changes decoder `instance_id`'s channels and options in place (its id and
/// place in the order stay). Options the spec leaves out keep their value;
/// the channels are replaced by `spec.channels`. It decodes again.
pub async fn update_decoder(instance_id: String, spec: DecoderSpec) -> Result<(), PxError> {
    let instance = instance_id.clone();
    let r = core::try_call(move || {
        cxx(ffi::update_decoder(
            &instance_id,
            spec.option_pairs(),
            spec.channel_bindings(),
            spec.label.as_deref().unwrap_or(""),
        ))
    })
    .await;
    log_op!("update_decoder", r, "instance" => instance);
    r
}

// ---- glitch filter ----
pub async fn glitch_state() -> Result<GlitchFilterState, PxError> {
    core::call(read_glitch_state).await
}
/// Reads the glitch filter state; on the core thread.
pub fn read_glitch_state() -> GlitchFilterState {
    ffi::glitch_state().into()
}
/// Applies the settings of `channels` (PXTOOL's Apply): glitch removal and
/// invert, replacing the filter already applied. Returns the regions flipped.
pub async fn glitch_apply(channels: Vec<GlitchChannel>) -> Result<f64, PxError> {
    let raw: Vec<ffi::GlitchChannelRaw> = channels.iter().map(Into::into).collect();
    core::try_call(move || cxx(ffi::glitch_apply(&raw)).map(|n| n as f64)).await
}
/// Takes the filter out of the data and resets the settings.
pub async fn glitch_clear() -> Result<(), PxError> {
    core::try_call(move || cxx(ffi::glitch_clear())).await
}
// ---- trigger ----

/// The trigger settings and what the device allows.
pub async fn trigger_state() -> Result<TriggerState, PxError> {
    core::call(read_trigger_state).await
}

/// Reads the trigger state; on the core thread.
pub fn read_trigger_state() -> TriggerState {
    TriggerState {
        capabilities: ffi::trigger_capabilities().into(),
        logic: ffi::logic_trigger().into(),
        dso: ffi::dso_trigger().into(),
    }
}

/// Applies the logic trigger.
pub async fn set_logic_trigger(trigger: LogicTrigger) -> Result<(), PxError> {
    let r = core::try_call(move || cxx(ffi::set_logic_trigger(&(&trigger).into()))).await;
    log_op!("set_logic_trigger", r);
    r
}

/// Applies the oscilloscope trigger.
pub async fn set_dso_trigger(trigger: DsoTrigger) -> Result<(), PxError> {
    let raw = trigger.to_raw()?;
    let r = core::try_call(move || cxx(ffi::set_dso_trigger(&raw))).await;
    log_op!("set_dso_trigger", r);
    r
}

pub async fn remove_decoder(instance_id: String) -> Result<(), PxError> {
    let instance = instance_id.clone();
    let r = core::try_call(move || cxx(ffi::remove_decoder(&instance_id))).await;
    log_op!("remove_decoder", r, "instance" => instance);
    r
}

pub async fn decoders() -> Result<Vec<DecoderState>, PxError> {
    core::call(|| ffi::decoders().into_iter().map(Into::into).collect()).await
}

/// Waits until no decoder is running or about to run; their states.
pub async fn wait_for_decoders(timeout_ms: u64) -> Result<Vec<DecoderState>, PxError> {
    let settled = |list: &Vec<DecoderState>| {
        list.iter().all(|d| !d.running && (d.progress >= 1.0 || d.error.is_some() || d.missing_channels))
    };
    wait_until(decoders, settled, timeout_ms).await
}

pub async fn annotations(query: AnnotationQuery) -> Result<AnnotationPage, PxError> {
    let start = query.start.map(|s| sample_arg(s, "start")).transpose()?.unwrap_or(0);
    let end = query.end.map(|s| sample_arg(s, "end")).transpose()?.unwrap_or(u64::MAX);
    let offset = query.offset.map(|s| sample_arg(s, "offset")).transpose()?.unwrap_or(0);
    let limit = query.limit.unwrap_or(1000);
    if !(1..=10_000).contains(&limit) {
        return Err(PxError::invalid("`limit` must be from 1 to 10000"));
    }
    let row = query.row.unwrap_or(-1);
    let id = query.instance_id;
    let time_order = match query.order.as_deref() {
        None | Some("row") => false,
        Some("time") => true,
        Some(other) => return Err(PxError::invalid(format!("`order` is `row` or `time`, not `{other}`"))),
    };
    core::try_call(move || cxx(ffi::annotations(&id, row, start, end, offset, limit, time_order)).map(Into::into))
        .await
}
/// Removes layer `index` of the decoders stacked on `instance_id` (0 is the
/// first above it) and the layers above that one.
pub async fn remove_stacked_decoder(instance_id: String, index: u32) -> Result<(), PxError> {
    let instance = instance_id.clone();
    let r = core::try_call(move || cxx(ffi::remove_stacked_decoder(&instance_id, index))).await;
    log_op!("remove_stacked_decoder", r, "instance" => instance, "layer" => index);
    r
}
/// Sets options of stacked layer `index` of `instance_id` (0 is the first
/// above it); options left out keep their value. It decodes again.
pub async fn update_stacked_decoder(
    instance_id: String,
    index: u32,
    options: BTreeMap<String, JsonValue>,
) -> Result<(), PxError> {
    let pairs = DecoderSpec { options: Some(options), ..Default::default() }.option_pairs();
    let instance = instance_id.clone();
    let r = core::try_call(move || cxx(ffi::update_stacked_decoder(&instance_id, index, pairs))).await;
    log_op!("update_stacked_decoder", r, "instance" => instance, "layer" => index);
    r
}
/// Shows or hides lane `lane` (`DecoderLane.index`) of `instance_id` on the
/// waveform.
pub async fn set_decoder_lane_shown(instance_id: String, lane: i32, shown: bool) -> Result<(), PxError> {
    core::try_call(move || cxx(ffi::set_decoder_lane_shown(&instance_id, lane, shown))).await
}
/// Shows or hides the rows of layer `layer` of `instance_id` on the waveform
/// (0 is the decoder, 1.. its stacked decoders).
pub async fn set_decoder_layer_shown(instance_id: String, layer: u32, shown: bool) -> Result<(), PxError> {
    core::try_call(move || cxx(ffi::set_decoder_layer_shown(&instance_id, layer, shown))).await
}
/// Decodes samples `range` (first, last) of the capture only; `None` for the
/// whole capture. It decodes again.
pub async fn set_decode_range(instance_id: String, range: Option<(u64, u64)>) -> Result<(), PxError> {
    let (start, end) = range.unwrap_or((0, 0));
    core::try_call(move || cxx(ffi::set_decode_range(&instance_id, range.is_some(), start, end))).await
}
/// How the numbers in a decoder's annotations read.
pub async fn set_annotation_format(instance_id: String, format: String) -> Result<(), PxError> {
    core::try_call(move || cxx(ffi::set_annotation_format(&instance_id, &format))).await
}
/// The annotations of a decoder with `query.keyword` in a text, in time order.
pub async fn search_annotations(query: AnnotationSearchQuery) -> Result<AnnotationSearchResult, PxError> {
    if query.keyword.is_empty() {
        return Err(PxError::invalid("the keyword is empty"));
    }
    let limit = query.limit.unwrap_or(10_000);
    if !(1..=100_000).contains(&limit) {
        return Err(PxError::invalid("`limit` must be from 1 to 100000"));
    }
    let row = query.row.unwrap_or(-1);
    let case = query.case_sensitive.unwrap_or(false);
    core::try_call(move || {
        cxx(ffi::search_annotations(&query.instance_id, &query.keyword, row, case, limit)).map(Into::into)
    })
    .await
}

/// Restores decoders from a session file's `decoders` JSON (PXTOOL's
/// format, legacy ids included).
pub async fn load_decoders(json: String) -> Result<Vec<DecoderLoadResult>, PxError> {
    core::try_call(move || cxx(ffi::load_decoders(&json)).map(|r| r.into_iter().map(Into::into).collect()))
        .await
}

// ---- files ----

pub async fn export_formats() -> Result<Vec<ExportFormat>, PxError> {
    core::call(|| ffi::export_formats().into_iter().map(Into::into).collect()).await
}

/// The formats files are imported from, in libsigrok's order.
pub async fn import_formats() -> Result<Vec<ImportFormat>, PxError> {
    core::call(|| ffi::import_formats().into_iter().map(Into::into).collect()).await
}
/// How `path` is imported as `format`: a CSV that DSView exported switches
/// to `csv` with its sample rate and channels preset. Reads only the file's
/// head; nothing changes.
pub async fn import_plan(path: String, format: String) -> Result<ImportPlan, PxError> {
    core::try_call(move || cxx(ffi::import_plan(&path, &format)).map(Into::into)).await
}
/// Imports `path` with `format` into a new session and makes it the active
/// one; returns its id. Options left out take the format's defaults. A bad
/// value is `invalidRequest`; a file that cannot be imported is
/// `loadFailed` with the message `import:<reason>`, and nothing is created.
pub async fn import_file(path: String, format: String, options: Vec<ExportOptionValue>) -> Result<i32, PxError> {
    let (file, id) = (path.clone(), format.clone());
    let r = match options.iter().map(ExportOptionValue::to_raw).collect::<Result<Vec<_>, _>>() {
        Ok(values) => core::try_call(move || cxx(ffi::import_file(&path, &format, &values))).await,
        Err(e) => Err(e),
    };
    log_op!("import_file", r, "path" => file, "format" => id, "session" => r.as_ref().ok().copied());
    r
}
/// Saves (`save`) or exports to `path`; resolves when the file is written,
/// calling `progress` (0..1) about every 100 ms meanwhile. The writing runs
/// on StoreSession's thread and a helper thread waits for it, so neither
/// the core thread nor the caller blocks.
async fn store(
    save: bool,
    path: String,
    format: String,
    request: ffi::ExportRequestRaw,
    mut progress: impl FnMut(f64),
) -> Result<(), PxError> {
    core::try_call(move || cxx(ffi::store_start(save, &path, &format, &request))).await?;
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        ffi::store_wait();
        let _ = tx.send(());
    });
    let mut rx = rx.fuse();
    loop {
        let tick = Box::pin(core::delay(100));
        match future::select(&mut rx, tick).await {
            future::Either::Left(_) => break,
            future::Either::Right(_) => {
                let p = core::call(ffi::store_progress).await?;
                if p.total > 0 {
                    progress((p.written as f64 / p.total as f64).min(1.0));
                }
            }
        }
    }
    // Before finish: it takes the session away.
    let cancelled = core::call(ffi::store_cancelled).await?;
    let result = core::try_call(|| cxx(ffi::store_finish())).await;
    if result.is_ok() && cancelled {
        return Err(PxError::new(PxErrorCode::Cancelled, "cancelled"));
    }
    if result.is_ok() {
        progress(1.0);
    }
    result
}
/// Asks the running save or export to stop. It resolves with
/// `PxErrorCode::Cancelled` and the partly written file is removed. Does
/// nothing when none runs.
pub async fn cancel_store() -> Result<(), PxError> {
    crate::protocol_export::cancel();
    core::call(ffi::store_cancel).await
}
/// Writes a decoder's annotations to a file (PXTOOL's protocol list export).
pub async fn export_protocol(options: ProtocolExportOptions, progress: impl FnMut(f64)) -> Result<(), PxError> {
    let (file, instance) = (options.path.clone(), options.instance_id.clone());
    let r = crate::protocol_export::export(options, progress).await;
    log_op!("export_protocol", r, "path" => file, "instance" => instance);
    r
}

/// Saves the session (data and decoders) to `path` (`.dsl`).
pub async fn save(path: String, progress: impl FnMut(f64)) -> Result<(), PxError> {
    let request = ExportOptions::default().request()?;
    let file = path.clone();
    let r = store(true, path, String::new(), request, progress).await;
    log_op!("save", r, "path" => file);
    r
}

/// Exports the data to `options.path`.
pub async fn export(options: ExportOptions, progress: impl FnMut(f64)) -> Result<(), PxError> {
    let request = options.request()?;
    let (file, format) = (options.path.clone(), options.format.clone().unwrap_or_default());
    let r = store(false, options.path, options.format.unwrap_or_default(), request, progress).await;
    log_op!("export", r, "path" => file, "format" => format);
    r
}

// ---- search ----

/// The next (`forward`) or previous sample where `pattern` matches, after or
/// before sample `from`. `pattern` has one condition per channel, channel 0
/// first: `0 1 X R F C` (low, high, any, rising, falling, either edge).
/// `None` when there is no match.
pub async fn search(from: u64, forward: bool, pattern: String) -> Result<Option<u64>, PxError> {
    let hit = core::try_call(move || cxx(ffi::search(from, forward, &pattern))).await?;
    Ok(u64::try_from(hit).ok())
}

/// Every sample where `pattern` matches, in order, at most `limit`.
pub async fn search_all(pattern: String, limit: u32) -> Result<SearchResult, PxError> {
    core::try_call(move || cxx(ffi::search_all(&pattern, limit)).map(Into::into)).await
}

// ---- device options ----

pub async fn device_options() -> Result<Vec<DeviceOption>, PxError> {
    core::call(|| ffi::list_device_options().into_iter().map(Into::into).collect()).await
}

/// Sets device option `id`; `value` must have exactly one field.
pub async fn set_device_option(id: String, value: DeviceOptionValue) -> Result<(), PxError> {
    // In the order of the bridge's `given`: 0 bool, 1 choice, 2 number.
    let set = [value.bool_value.is_some(), value.choice_value.is_some(), value.number_value.is_some()];
    if set.iter().filter(|s| **s).count() != 1 {
        return Err(PxError::invalid("a device option value has exactly one of boolValue, numberValue and choiceValue"));
    }
    let given = set.iter().position(|s| *s).unwrap_or(0) as i32;
    let option = id.clone();
    // The one value that is set, as the log shows it: `true`, `1.5` or `2X`.
    let value_log = match (value.bool_value, value.number_value, &value.choice_value) {
        (Some(b), _, _) => serde_json::json!(b),
        (_, Some(n), _) => serde_json::json!(n),
        (_, _, Some(c)) => serde_json::json!(c),
        _ => serde_json::Value::Null,
    };
    let r = core::try_call(move || {
        cxx(ffi::set_device_option(
            &id,
            given,
            value.bool_value.unwrap_or(false),
            value.number_value.unwrap_or(0.0),
            value.choice_value.as_deref().unwrap_or(""),
        ))
    })
    .await;
    log_op!("set_device_option", r, "option" => option, "value" => value_log);
    r
}
// ---- functions ----
/// Math, FFT and the XY plot.
pub async fn functions() -> Result<FunctionState, PxError> {
    core::call(|| ffi::functions_state().into()).await
}
/// Changes the math channel.
pub async fn set_math(patch: MathPatch) -> Result<(), PxError> {
    let a = patch.to_args()?;
    core::try_call(move || {
        cxx(ffi::set_math(
            a.enabled.is_some(),
            a.enabled.unwrap_or(false),
            a.op.is_some(),
            a.op.unwrap_or(0),
            a.sources.is_some(),
            a.sources.map_or(0, |s| s.0),
            a.sources.map_or(0, |s| s.1),
            a.vdiv.is_some(),
            a.vdiv.unwrap_or(0),
            a.zero.is_some(),
            a.zero.unwrap_or(0.0),
        ))
    })
    .await
}
/// Changes the FFT.
pub async fn set_fft(patch: FftPatch) -> Result<(), PxError> {
    let a = patch.to_args()?;
    core::try_call(move || {
        cxx(ffi::set_fft(
            a.enabled.is_some(),
            a.enabled.unwrap_or(false),
            a.source.is_some(),
            a.source.unwrap_or(0),
            a.length.is_some(),
            a.length.unwrap_or(0),
            a.interval.is_some(),
            a.interval.unwrap_or(0),
            a.window.is_some(),
            a.window.unwrap_or(0),
            a.dc_ignored.is_some(),
            a.dc_ignored.unwrap_or(false),
            a.y_mode.is_some(),
            a.y_mode.unwrap_or(0),
            a.dbv_range.is_some(),
            a.dbv_range.unwrap_or(0),
        ))
    })
    .await
}
/// Changes the XY plot.
pub async fn set_xy(patch: XyPatch) -> Result<(), PxError> {
    let a = patch.to_args()?;
    core::try_call(move || {
        cxx(ffi::set_xy(
            a.enabled.is_some(),
            a.enabled.unwrap_or(false),
            a.x.is_some(),
            a.x.unwrap_or(0),
            a.y.is_some(),
            a.y.unwrap_or(0),
            a.percent.is_some(),
            a.percent.unwrap_or(0),
        ))
    })
    .await
}
/// Zooms the spectrum by `steps` around `anchor` (0 to 1 across the view).
pub async fn fft_zoom(steps: f64, anchor: f64) -> Result<(), PxError> {
    core::try_call(move || cxx(ffi::fft_zoom(steps, anchor))).await
}
/// Pans the spectrum by `delta` visible widths.
pub async fn fft_pan(delta: f64) -> Result<(), PxError> {
    core::try_call(move || cxx(ffi::fft_pan(delta))).await
}
/// Shows the whole spectrum.
pub async fn fft_zoom_fit() -> Result<(), PxError> {
    core::try_call(move || cxx(ffi::fft_zoom_fit())).await
}
