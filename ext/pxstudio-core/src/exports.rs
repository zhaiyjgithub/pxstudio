//! What TSX imports from `pxstudio-core` (design §5.1).
//!
//! Plain data and events: devices, the session's state as accessors
//! (`Accessor<T>`, written by the pump), and methods that change it. No
//! call is shaped after a dialog or a dock; the UI presents the data as it
//! likes. Every call that reaches the core is `async`: it runs on the core
//! thread and resolves when the core answers, so the engine thread never
//! waits. Failures reject with an `Error` whose `code` names a
//! `PxErrorCode` (`"decoderNotFound"`).

use nsh_core::{JsonValue, prelude::*};
use std::collections::BTreeMap;

use std::cell::Cell;

use crate::{
    api,
    error::PxError,
    model::*,
    pump::{self, Dirty},
    render, viewport,
};

/// An animated zoom's length (design 6.4: `base`, ease-in-out).
const ZOOM_MS: f32 = 240.0;

thread_local! {
    /// The animated value the renderer's `viewMix` is bound to (engine
    /// thread; one per surface would need a key, there is one surface).
    static VIEW_MIX: Cell<Option<AnimatedValue>> = const { Cell::new(None) };
}

/// The view-mix value, made on first use.
fn view_mix() -> AnimatedValue {
    VIEW_MIX.with(|cell| {
        cell.get().unwrap_or_else(|| {
            let value = animated_value(1.0);
            cell.set(Some(value));
            value
        })
    })
}

/// Moves the view-mix value to `toward`, over `ZOOM_MS`, or at once when
/// the user asks for less motion.
fn drive_view_mix(toward: Option<f32>) {
    let Some(toward) = toward else { return };
    let mix = view_mix();
    if reduce_motion() {
        mix.set(toward);
    } else {
        mix.set(1.0 - toward);
        let _ = mix.timing(toward, ZOOM_MS, Easing::EaseInOut);
    }
}


/// Refreshes the signals `dirty` names on this surface, so a method's
/// change is in its accessors when its promise resolves.
async fn settle(dirty: Dirty) -> Result<(), PxError> {
    pump::ensure();
    pump::refresh(dirty).await
}

const DEVICE_CHANGE: Dirty = Dirty {
    capture: true,
    config: true,
    traces: true,
    view: true,
    decoders: true,
    device: true,
    devices: true,
    trigger: true,
    glitch: true,
    options: true,
    probes: true,
    measures: true,
    functions: true,
    sessions: true,
    high_rate: false,
};

const TRIGGER_ONLY: Dirty = Dirty {
    capture: false,
    config: false,
    traces: false,
    view: false,
    decoders: false,
    device: false,
    devices: false,
    trigger: true,
    glitch: false,
    options: false,
    probes: false,
    measures: false,
    functions: false,
    sessions: false,
    high_rate: false,
};

/// The glitch filter changed the data: what reads it follows.
const GLITCH_CHANGE: Dirty = Dirty { glitch: true, capture: true, view: true, decoders: true, ..only(false, false, false, false, false) };
/// A channel's vertical settings changed; its trace data scale follows.
const PROBES_ONLY: Dirty = Dirty { probes: true, measures: true, view: true, ..only(false, false, false, false, false) };

/// Math, FFT or XY settings changed.
const FUNCTIONS_ONLY: Dirty = Dirty { functions: true, view: true, ..only(false, false, false, false, false) };
const fn only(capture: bool, config: bool, traces: bool, view: bool, decoders: bool) -> Dirty {
    Dirty { capture, config, traces, view, decoders, device: false, devices: false, trigger: false, glitch: false, options: false, probes: false, measures: false, functions: false, sessions: false, high_rate: false }
}

/// The results of the last decoder restore (`openFile`, `loadDecoders`).
#[derive(Clone, Default, PartialEq)]
struct LastLoad(Vec<DecoderLoadResult>);

/// Devices, the session, and the core's messages.
#[module]
pub struct App;

#[module]
impl App {
    /// The devices the app can open; updates on hot-plug and when files
    /// are opened.
    pub fn devices(_cx: &mut ModuleCx) -> Signal<Vec<DeviceInfo>> {
        pump::ensure();
        global::<Vec<DeviceInfo>>()
    }

    /// The app's sessions in tab order; exactly one is `active`. Updates
    /// when one is created, closed or activated, and while a session in the
    /// background changes.
    pub fn sessions(_cx: &mut ModuleCx) -> Signal<Vec<SessionInfo>> {
        pump::ensure();
        global::<Vec<SessionInfo>>()
    }

    /// The open device; `null` until the core has started.
    pub fn device(_cx: &mut ModuleCx) -> Signal<Option<CurrentDevice>> {
        pump::ensure();
        global::<Option<CurrentDevice>>()
    }

    /// The core's recent messages for the user (the last 100), oldest
    /// first; each new one has a higher `id`.
    pub fn messages(_cx: &mut ModuleCx) -> Signal<Vec<Message>> {
        pump::ensure();
        global::<Vec<Message>>()
    }

    /// The core's log: the records the log file gets, oldest first (the
    /// newest 2000, in batches about every 200 ms); each has a higher `id`.
    pub fn log_lines(_cx: &mut ModuleCx) -> Signal<Vec<LogLine>> {
        pump::ensure();
        global::<Vec<LogLine>>()
    }
    /// The system's folder for temporary files, without a trailing
    /// separator: `$TMPDIR` (else `/tmp`) on macOS and Linux, `%TEMP%` on
    /// Windows. Grants no file access.
    pub fn temp_dir() -> String {
        let dir = std::env::temp_dir().to_string_lossy().into_owned();
        let trimmed = dir.trim_end_matches(['/', '\\']);
        // Keep a root ("/", "C:\") whole.
        if trimmed.is_empty() || trimmed.ends_with(':') { dir } else { trimmed.to_owned() }
    }
    /// The active session, once the core has started.
    pub async fn session() -> Result<Session, JsError> {
        settle(DEVICE_CHANGE).await?;
        Ok(Session {})
    }

    /// Opens device `id` (from `devices`) in the session.
    pub async fn open_device(id: String) -> Result<Session, JsError> {
        api::open_device(id).await?;
        settle(DEVICE_CHANGE).await?;
        Ok(Session {})
    }

    /// Opens a data file (`.dsl`) in the session: reads its data and
    /// restores its decoders (`Session.loadResults`).
    pub async fn open_file(path: String) -> Result<Session, JsError> {
        let results = api::open_file(path).await?;
        global::<LastLoad>().set(LastLoad(results));
        settle(DEVICE_CHANGE).await?;
        Ok(Session {})
    }

    /// Opens a data file in a session of its own and makes it the active
    /// one: reads its data and restores its decoders (`Session.loadResults`).
    /// Nothing is created when the file cannot be opened.
    pub async fn open_file_in_new_tab(path: String) -> Result<Session, JsError> {
        let (_, results) = api::create_session(path).await?;
        global::<LastLoad>().set(LastLoad(results));
        settle(DEVICE_CHANGE).await?;
        Ok(Session {})
    }

    /// Creates a session on the demo device and makes it the active one.
    pub async fn create_session() -> Result<SessionInfo, JsError> {
        let (id, _) = api::create_session(String::new()).await?;
        settle(DEVICE_CHANGE).await?;
        let list = api::sessions().await?;
        list.into_iter()
            .find(|s| s.id == id)
            .ok_or_else(|| PxError::new(crate::error::PxErrorCode::InternalError, "the new session is gone").into())
    }

    /// Makes session `id` (from `sessions`) the active one. The session that
    /// leaves stops its capture and keeps its data and settings.
    pub async fn activate_session(id: i32) -> Result<Session, JsError> {
        api::activate_session(id).await?;
        settle(DEVICE_CHANGE).await?;
        Ok(Session {})
    }

    /// Closes session `id`; the neighbour on the right (else the left) becomes
    /// the active one when it was. Rejects with `invalidRequest` for the last
    /// session.
    pub async fn close_session(id: i32) -> Result<(), JsError> {
        api::close_session(id).await?;
        settle(DEVICE_CHANGE).await?;
        Ok(())
    }

    /// Shows the system's open dialog for one file and resolves the path
    /// the user picked, or `null` when cancelled. Rejects with
    /// `invalidState` when the dialog cannot show.
    pub async fn pick_open_path(options: Option<PickOpenPathOptions>) -> Result<Option<String>, JsError> {
        let dialog = open_dialog_from(&options.unwrap_or_default());
        match dialog.open_file().await {
            Ok(path) => Ok(path.map(|p| p.to_string_lossy().into_owned())),
            Err(text) => Err(PxError::new(crate::error::PxErrorCode::InvalidState, text).into()),
        }
    }
    /// The log settings and this start's log file's state (path, whether it
    /// exists, its size). Read it again after `setLogOptions`,
    /// `clearLogFile` and when the log is shown.
    pub async fn log_options() -> Result<LogOptions, JsError> {
        Ok(api::log_options().await?)
    }
    /// Sets what is logged (`level` 0 to 5: none, error, warning, info,
    /// debug, detail) and whether it is written to the log file. Rejects with
    /// `invalidRequest` for another level.
    pub async fn set_log_options(settings: LogSettings) -> Result<(), JsError> {
        Ok(api::set_log_options(settings).await?)
    }
    /// Empties this start's log file.
    pub async fn clear_log_file() -> Result<(), JsError> {
        Ok(api::clear_log_file().await?)
    }
    /// Opens the folder of the log files with the system's program for it.
    /// Rejects with `invalidState` when there is no folder.
    pub async fn open_log_file() -> Result<(), JsError> {
        Ok(api::open_log_file().await?)
    }
    /// The display options the core acts on: auto scroll to the newest logic
    /// data while it streams, centre the view on the trigger, and keep an
    /// aborted repeat capture's data.
    pub async fn display_options() -> Result<DisplayOptions, JsError> {
        Ok(api::display_options().await?)
    }
    /// Sets the display options (all three; read them with `displayOptions`).
    pub async fn set_display_options(options: DisplayOptions) -> Result<(), JsError> {
        Ok(api::set_display_options(options).await?)
    }
    /// The formats files are imported from (libsigrok's input modules), in
    /// PXTOOL's menu order.
    pub async fn import_formats() -> Result<Vec<ImportFormat>, JsError> {
        Ok(api::import_formats().await?)
    }
    /// How `path` is imported as `formatId`: a CSV that DSView exported
    /// switches to `"csv"` with its sample rate and channels preset in
    /// `options`; otherwise the format as given, no presets. Reads only the
    /// file's head. Rejects with `loadFailed` (`import:unsupportedFormat`)
    /// for an unknown format.
    pub async fn import_plan(path: String, format_id: String) -> Result<ImportPlan, JsError> {
        Ok(api::import_plan(path, format_id).await?)
    }
    /// Imports `path` with format `formatId` into a session of its own and
    /// makes it the active one. `options` are set over the format's
    /// defaults (a 64-bit or numeric-choice option as decimal `textValue`).
    /// Rejects with `invalidRequest` for a bad option value, and with
    /// `loadFailed`, message `import:<reason>` (`openFailed`, `parseFailed`,
    /// `noDevice`, ...), when the file cannot be imported; nothing is created
    /// then and the previous session stays active.
    pub async fn import_file(path: String, format_id: String, options: Vec<ExportOptionValue>) -> Result<Session, JsError> {
        api::import_file(path, format_id, options).await?;
        global::<LastLoad>().set(LastLoad(Vec::new()));
        settle(DEVICE_CHANGE).await?;
        Ok(Session {})
    }
    /// The formats the session exports to.
    pub async fn export_formats() -> Result<Vec<ExportFormat>, JsError> {
        Ok(api::export_formats().await?)
    }
}

/// The protocol decoders (C plugins).
#[module]
pub struct Decoders;

#[module]
impl Decoders {
    /// Every decoder the app can add, with its channels and options.
    pub async fn list() -> Result<Vec<DecoderInfo>, JsError> {
        Ok(api::available_decoders().await?)
    }
}

/// The capture session: capture control, sampling, channels, viewport,
/// cursors, measurements, decoders and files. Get it from `App.session`,
/// `App.openDevice` or `App.openFile`.
#[class]
pub struct Session {}

#[class]
impl Session {
    // ---- state ----

    /// The capture's state and progress (updates about 60 times a second
    /// while capturing).
    pub async fn capture(this: Instance<Self>) -> Signal<CaptureStatus> {
        let _ = this;
        pump::ensure();
        global::<CaptureStatus>()
    }

    /// The sampling settings and their choices.
    pub async fn sample_config(this: Instance<Self>) -> Signal<SampleConfig> {
        let _ = this;
        pump::ensure();
        global::<SampleConfig>()
    }

    /// The device's channels.
    pub async fn traces(this: Instance<Self>) -> Signal<Vec<TraceInfo>> {
        let _ = this;
        pump::ensure();
        global::<Vec<TraceInfo>>()
    }

    /// The viewport, cursors and measure point.
    pub async fn view_state(this: Instance<Self>) -> Signal<ViewState> {
        let _ = this;
        pump::ensure();
        global::<ViewState>()
    }

    /// The session's decoders and their progress.
    pub async fn decoders(this: Instance<Self>) -> Signal<Vec<DecoderState>> {
        let _ = this;
        pump::ensure();
        global::<Vec<DecoderState>>()
    }

    /// The trigger settings and what the device allows; updates after
    /// `setLogicTrigger`, `setDsoTrigger` and when the device or its mode
    /// changes.
    pub async fn trigger(this: Instance<Self>) -> Signal<TriggerState> {
        let _ = this;
        pump::ensure();
        global::<TriggerState>()
    }

    /// The glitch filter and signal invert: the settings per logic channel,
    /// whether they are in the data, and `block` when they cannot run;
    /// updates after `applyGlitchFilter`, `clearGlitchFilter` and with the data.
    pub async fn glitch_filter(this: Instance<Self>) -> Signal<GlitchFilterState> {
        let _ = this;
        pump::ensure();
        global::<GlitchFilterState>()
    }
    /// The settings the device's driver lists (thresholds, clock edge,
    /// buffers, PWM, ...), each with its kind, value and limits; updates
    /// after `setDeviceOption` and when the device or its mode changes.
    pub async fn device_options(this: Instance<Self>) -> Signal<Vec<DeviceOption>> {
        let _ = this;
        pump::ensure();
        global::<Vec<DeviceOption>>()
    }

    /// The vertical settings of each oscilloscope or analog channel
    /// (volts per division, zero line, coupling, probe attenuation, and
    /// what the device offers); empty in logic mode. Updates after
    /// `setChannelConfig`, while an auto set runs and when the device or
    /// its mode changes.
    pub async fn channel_configs(this: Instance<Self>) -> Signal<Vec<ChannelConfig>> {
        let _ = this;
        pump::ensure();
        global::<Vec<ChannelConfig>>()
    }

    /// Math, FFT and the XY plot of oscilloscope mode: whether each is
    /// available (oscilloscope mode with enough enabled channels), on, and
    /// its settings. Updates after `setMath` and when the device, its mode
    /// or the enabled channels change (which turns the functions off).
    pub async fn functions(this: Instance<Self>) -> Signal<FunctionState> {
        let _ = this;
        pump::ensure();
        global::<FunctionState>()
    }
    /// The oscilloscope's automatic measurements of each enabled channel
    /// (frequency, period, duty, levels, rise and fall time, ...): one entry
    /// per channel and `DsoMeasurementKind`, with `value` `null` where the
    /// scope has none. Updates with each frame; empty outside oscilloscope
    /// mode.
    pub async fn dso_measurements(this: Instance<Self>) -> Signal<Vec<DsoMeasurement>> {
        let _ = this;
        pump::ensure();
        global::<Vec<DsoMeasurement>>()
    }

    // ---- capture ----

    /// Starts a capture (`instant`: without waiting for the trigger).
    pub async fn start(this: Instance<Self>, instant: Option<bool>) -> Result<(), JsError> {
        let _ = this;
        api::start_capture(instant.unwrap_or(false)).await?;
        settle(only(true, false, false, true, false)).await?;
        Ok(())
    }

    /// Stops the running capture; resolves once it is asked to stop.
    pub async fn stop(this: Instance<Self>) -> Result<(), JsError> {
        let _ = this;
        api::stop_capture().await?;
        settle(only(true, false, false, false, false)).await?;
        Ok(())
    }

    /// Resolves with the final status once the running capture ends
    /// (rejects after `timeoutMs`, 5 minutes when left out).
    pub async fn wait_for_capture(this: Instance<Self>, timeout_ms: Option<f64>) -> Result<CaptureStatus, JsError> {
        let _ = this;
        let status = api::wait_for_capture(timeout(timeout_ms)).await?;
        settle(only(true, false, true, true, true)).await?;
        Ok(status)
    }

    /// Sets the sample rate in Hz (one of `sampleConfig().sampleRates`).
    pub async fn set_sample_rate(this: Instance<Self>, rate: f64) -> Result<(), JsError> {
        let _ = this;
        api::set_sample_rate(sample_arg(rate, "rate")?).await?;
        settle(only(false, true, false, true, false)).await?;
        Ok(())
    }

    /// Sets the samples per capture.
    pub async fn set_sample_limit(this: Instance<Self>, limit: f64) -> Result<(), JsError> {
        let _ = this;
        api::set_sample_limit(sample_arg(limit, "limit")?).await?;
        settle(only(false, true, false, true, false)).await?;
        Ok(())
    }

    /// Sets the oscilloscope's time per division in ns (one of
    /// `sampleConfig().timebases`); the sample rate and the view follow.
    /// Rejected outside DSO mode, during an instant capture and for a value
    /// the device does not offer.
    pub async fn set_timebase(this: Instance<Self>, ns: f64) -> Result<(), JsError> {
        let _ = this;
        api::set_timebase(sample_arg(ns, "ns")?).await?;
        settle(only(false, true, false, true, false)).await?;
        Ok(())
    }
    /// Switches the device's work mode.
    pub async fn set_work_mode(this: Instance<Self>, mode: WorkMode) -> Result<(), JsError> {
        let _ = this;
        api::set_work_mode(mode).await?;
        settle(DEVICE_CHANGE).await?;
        Ok(())
    }

    /// Sets how captures repeat: once, again after each, or rolling. On the
    /// demo in logic mode another mode also sets the pattern, as PXTOOL:
    /// Single `protocol` (with its decoders), Repeat and Loop `random`.
    pub async fn set_collect_mode(this: Instance<Self>, mode: CollectMode) -> Result<(), JsError> {
        let _ = this;
        api::set_collect_mode(mode).await?;
        // The demo's pattern may have rebuilt the channels and the decoders.
        settle(DEVICE_CHANGE).await?;
        Ok(())
    }
    /// Sets the seconds between captures in Repeat mode (0.1 to 10).
    pub async fn set_repeat_interval(this: Instance<Self>, seconds: f64) -> Result<(), JsError> {
        let _ = this;
        api::set_repeat_interval(seconds).await?;
        settle(only(false, true, false, true, false)).await?;
        Ok(())
    }
    /// Sets the demo device's data pattern (one of
    /// `sampleConfig().patterns`).
    pub async fn set_demo_pattern(this: Instance<Self>, pattern: String) -> Result<(), JsError> {
        let _ = this;
        api::set_demo_pattern(pattern).await?;
        settle(DEVICE_CHANGE).await?;
        Ok(())
    }

    /// Sets device option `id` (from `deviceOptions`) to `value`, which has
    /// only the field of the option's kind. Not while capturing. Rejects with
    /// `invalidRequest` for an unknown id, a value of the wrong kind or
    /// outside the option's range or choices, and `configNotSupported` when
    /// the driver refuses.
    pub async fn set_device_option(this: Instance<Self>, id: String, value: DeviceOptionValue) -> Result<(), JsError> {
        let _ = this;
        api::set_device_option(id, value).await?;
        settle(DEVICE_CHANGE).await?;
        Ok(())
    }

    // ---- glitch filter ----

    /// Applies glitch removal and invert to the captured data (not while
    /// capturing; the capture must not be a loop capture), replacing the filter
    /// already applied. `channels` holds the settings per channel (threshold 1
    /// to 9999 samples). With nothing selected it removes the filter, or
    /// rejects with `invalidRequest` when there is none. Returns the number of
    /// regions flipped.
    pub async fn apply_glitch_filter(this: Instance<Self>, channels: Vec<GlitchChannel>) -> Result<f64, JsError> {
        let _ = this;
        let regions = api::glitch_apply(channels).await?;
        settle(GLITCH_CHANGE).await?;
        Ok(regions)
    }
    /// Takes the glitch filter and invert out of the data.
    pub async fn clear_glitch_filter(this: Instance<Self>) -> Result<(), JsError> {
        let _ = this;
        api::glitch_clear().await?;
        settle(GLITCH_CHANGE).await?;
        Ok(())
    }
    // ---- trigger ----

    /// Sets the logic analyzer's trigger (not while capturing). Rejects
    /// with `invalidRequest` for a bad pattern, position or stage count and
    /// `configNotSupported` for an advanced or serial trigger the device
    /// cannot run (stream mode).
    pub async fn set_logic_trigger(this: Instance<Self>, trigger: LogicTrigger) -> Result<(), JsError> {
        let _ = this;
        api::set_logic_trigger(trigger).await?;
        settle(TRIGGER_ONLY).await?;
        Ok(())
    }

    /// Sets the oscilloscope's trigger, also while the scope runs (not in
    /// an instant capture); a setting the
    /// device cannot change rejects with `configNotSupported`
    /// (`trigger().capabilities.dsoFields` lists what it can). `level` (mV
    /// at the probe input of `channel`) is applied when it differs from the
    /// level read last and must lie within `levelMin` to `levelMax`, else
    /// `invalidRequest`; every value is checked before one is applied.
    pub async fn set_dso_trigger(this: Instance<Self>, trigger: DsoTrigger) -> Result<(), JsError> {
        let _ = this;
        api::set_dso_trigger(trigger).await?;
        settle(TRIGGER_ONLY).await?;
        Ok(())
    }

    // ---- search ----

    /// The next (`forward`) or previous sample where `pattern` matches,
    /// after or before sample `from`; `null` when there is none. `pattern`
    /// has one condition per channel, channel 0 first: `0 1 X R F C` (low,
    /// high, any, rising, falling, either edge). Rejects with `noData`
    /// without a capture, `captureInProgress` while capturing and
    /// `invalidRequest` for a bad pattern.
    pub async fn search(this: Instance<Self>, from: f64, forward: bool, pattern: String) -> Result<Option<f64>, JsError> {
        let _ = this;
        let from = sample_arg(from, "from")?;
        Ok(api::search(from, forward, pattern).await?.map(|h| h as f64))
    }

    /// Every sample where `pattern` matches, in order; at most `limit`
    /// (10000 by default; `truncated` says there were more).
    pub async fn search_all(this: Instance<Self>, pattern: String, limit: Option<f64>) -> Result<SearchResult, JsError> {
        let _ = this;
        let limit = limit.unwrap_or(10_000.0);
        if !(1.0..=1_000_000.0).contains(&limit) {
            return Err(PxError::invalid("the limit is 1 to 1000000").into());
        }
        Ok(api::search_all(pattern, limit as u32).await?)
    }

    // ---- channels ----

    /// Changes channel `index`: its name, color or whether it is captured.
    pub async fn set_trace(this: Instance<Self>, index: i32, patch: TracePatch) -> Result<(), JsError> {
        let _ = this;
        api::set_trace(index, patch).await?;
        settle(only(false, true, true, false, false)).await?;
        Ok(())
    }

    /// Changes the vertical settings of oscilloscope or analog channel
    /// `index` (see `channelConfigs`), also while it captures (not in an
    /// instant capture). Every given value is checked before one is
    /// applied. Rejects with `channelNotFound` for an index that is no such
    /// channel (and in logic mode), `invalidState` for a channel that is
    /// off, `invalidRequest` for a value the device does not offer and
    /// `configInvalid` when the driver refuses.
    pub async fn set_channel_config(this: Instance<Self>, index: i32, patch: ChannelConfigPatch) -> Result<(), JsError> {
        let _ = this;
        api::set_channel_config(index, patch).await?;
        settle(PROBES_ONLY).await?;
        Ok(())
    }

    /// Changes the math channel (see `functions`), also while it captures.
    /// Every given value is checked before one is applied. Changing `op` or
    /// the sources starts the volts per division and the zero line over.
    /// Rejects with `invalidState` outside oscilloscope mode, with fewer
    /// than two enabled channels, for a source that is off, and for a scale
    /// or zero line while math is off; with `channelNotFound` for a source
    /// that is no oscilloscope channel; with `invalidRequest` for a value
    /// math does not offer.
    pub async fn set_math(this: Instance<Self>, patch: MathPatch) -> Result<(), JsError> {
        let _ = this;
        api::set_math(patch).await?;
        settle(FUNCTIONS_ONLY).await?;
        Ok(())
    }
    /// Changes the FFT (see `functions`), also while it captures. Every given
    /// value is checked before one is applied; one source runs at a time, so
    /// turning it on or moving `source` turns the others off. Rejects with
    /// `invalidState` outside oscilloscope mode, without an enabled channel
    /// and for a source that is off; with `channelNotFound` for a source that
    /// is no oscilloscope channel; with `invalidRequest` for a length,
    /// interval, window or dBV range the lists in `fft` do not offer.
    pub async fn set_fft(this: Instance<Self>, patch: FftPatch) -> Result<(), JsError> {
        let _ = this;
        api::set_fft(patch).await?;
        settle(FUNCTIONS_ONLY).await?;
        Ok(())
    }
    /// Changes the XY plot (see `functions`), also while it captures. Every
    /// given value is checked before one is applied. Rejects with
    /// `invalidState` outside oscilloscope mode, with fewer than two enabled
    /// channels and for an axis that is off; with `channelNotFound` for an
    /// axis that is no oscilloscope channel; with `invalidRequest` for a
    /// percent outside `percentMin` to 100 or not a whole number.
    pub async fn set_xy(this: Instance<Self>, patch: XyPatch) -> Result<(), JsError> {
        let _ = this;
        api::set_xy(patch).await?;
        settle(FUNCTIONS_ONLY).await?;
        Ok(())
    }
    /// Zooms the spectrum by `steps` (3/2 per step, negative zooms out)
    /// around `anchor`, 0 (left) to 1 (right) across the visible part. The
    /// view stays inside the spectrum. Rejects with `invalidState` while the
    /// FFT is off.
    pub async fn fft_zoom(this: Instance<Self>, steps: f64, anchor: f64) -> Result<(), JsError> {
        let _ = this;
        if !steps.is_finite() || !anchor.is_finite() {
            return Err(PxError::invalid("`steps` and `anchor` must be numbers").into());
        }
        api::fft_zoom(steps, anchor.clamp(0.0, 1.0)).await?;
        settle(FUNCTIONS_ONLY).await?;
        Ok(())
    }
    /// Moves the spectrum by `delta` visible widths (positive: right). The
    /// view stays inside the spectrum. Rejects with `invalidState` while the
    /// FFT is off.
    pub async fn fft_pan(this: Instance<Self>, delta: f64) -> Result<(), JsError> {
        let _ = this;
        if !delta.is_finite() {
            return Err(PxError::invalid("`delta` must be a number").into());
        }
        api::fft_pan(delta).await?;
        settle(FUNCTIONS_ONLY).await?;
        Ok(())
    }
    /// Shows the whole spectrum again (`scale` 1, `offset` 0). Rejects with
    /// `invalidState` while the FFT is off.
    pub async fn fft_zoom_fit(this: Instance<Self>) -> Result<(), JsError> {
        let _ = this;
        api::fft_zoom_fit().await?;
        settle(FUNCTIONS_ONLY).await?;
        Ok(())
    }
    /// The oscilloscope's auto set, PXTOOL's "Auto" button: while the scope
    /// runs it steps the volts per division and the time per division and
    /// sets the trigger level of channel `channel` until the display is
    /// steady (at most 10 s). `channelConfigs()[i].autoSet` is true while
    /// it runs. Rejects with `invalidState` outside oscilloscope mode or for
    /// a channel that is off, `captureNotStarted` when no capture runs,
    /// `captureInProgress` in an instant capture and `channelNotFound`.
    pub async fn dso_auto_set(this: Instance<Self>, channel: i32) -> Result<(), JsError> {
        let _ = this;
        api::dso_auto_set(channel).await?;
        settle(Dirty { probes: true, trigger: true, view: true, config: true, ..only(false, false, false, false, false) }).await?;
        Ok(())
    }

    // ---- viewport ----

    /// Reports the waveform's width in pixels.
    pub async fn set_view_width(this: Instance<Self>, width: f64) -> Result<ViewState, JsError> {
        let _ = this;
        if !(width.is_finite() && (1.0..=1.0e6).contains(&width)) {
            return Err(PxError::invalid("`width` must be from 1 to 1000000 pixels").into());
        }
        view(api::set_view_width(width.round() as i32).await).await
    }

    /// Zooms by `steps` (positive: in) around pixel `anchor` (left out:
    /// the centre).
    pub async fn zoom(this: Instance<Self>, steps: f64, anchor: Option<f64>) -> Result<ViewState, JsError> {
        let _ = this;
        let anchor = anchor.map(|a| a.clamp(0.0, 1.0e6).round() as i32);
        view(api::zoom(steps, anchor).await).await
    }

    /// Fits the whole capture into the width; animated (240 ms) unless
    /// `animate` is false.
    pub async fn zoom_fit(this: Instance<Self>, animate: Option<bool>) -> Result<ViewState, JsError> {
        let _ = this;
        if animate == Some(false) {
            return view(api::zoom_fit().await).await;
        }
        let (state, toward) = viewport::zoom_fit_animated().await?;
        drive_view_mix(toward);
        view(Ok(state)).await
    }

    /// Zooms by `steps` (positive: in) around pixel `anchor` (left out:
    /// the centre), animated (240 ms): for buttons, menus and shortcuts.
    pub async fn zoom_animated(this: Instance<Self>, steps: f64, anchor: Option<f64>) -> Result<ViewState, JsError> {
        let _ = this;
        let anchor = anchor.map(|a| a.clamp(0.0, 1.0e6).round() as i32);
        let (state, toward) = viewport::zoom_animated(steps, anchor).await?;
        drive_view_mix(toward);
        view(Ok(state)).await
    }

    /// The animated value to bind to the waveform's `viewMix` prop: animated
    /// zooms move it, and the renderer draws the zoom from it.
    pub async fn view_mix(this: Instance<Self>) -> AnimatedValue {
        let _ = this;
        view_mix()
    }

    /// The handle for the waveform's `session` prop.
    #[getter]
    pub fn render_handle(&self) -> f64 {
        1.0
    }

    // ---- pointer input on the waveform (coalesced in Rust) ----

    /// A wheel over the waveform: zooms around `x`, pans with `pan`
    /// (Shift), zooms finely with `fine` (Ctrl/⌘). Returns at once; bursts
    /// of wheel events become one view change.
    pub fn wheel(&self, event: WheelInput) {
        viewport::wheel(viewport::Wheel {
            x: event.x,
            dx: event.dx,
            dy: event.dy,
            lines: event.lines,
            fine: event.fine,
            pan: event.pan,
        });
    }

    /// A drag starts at `x`, `y` (points): it moves the Y cursor there if one
    /// is within 5 points of `y` on its lane (`lanes`: the analog lanes as
    /// drawn now), else the time cursor within 5 points of `x`, else pans.
    /// What it moves.
    pub fn drag_start(&self, x: f64, y: Option<f64>, lanes: Option<Vec<YLane>>) -> DragInfo {
        match viewport::drag_start_at(x, y, &lanes.unwrap_or_default()) {
            Some(viewport::DragTarget::Cursor { key, .. }) => DragInfo { cursor: Some(key as f64), y_cursor: None },
            Some(viewport::DragTarget::YCursor { key, .. }) => DragInfo { cursor: None, y_cursor: Some(key as f64) },
            _ => DragInfo { cursor: None, y_cursor: None },
        }
    }

    /// The drag is `dx` points right and `dy` points down from where it
    /// started (`dy` only moves a Y cursor).
    pub fn drag_move(&self, dx: f64, dy: Option<f64>) {
        viewport::drag_move_by(dx, dy.unwrap_or(0.0));
    }

    /// The drag ended (no inertia).
    pub fn drag_end(&self) {
        viewport::drag_end();
    }

    /// What is at `x`, `y` (points): the sample, the time cursor within 5
    /// points of `x`, the Y cursor within 5 points of `y`, and the analog lane
    /// under `y` with the volts there (`lanes` as for `dragStart`).
    pub fn hit_test(&self, x: f64, y: Option<f64>, lanes: Option<Vec<YLane>>) -> HitInfo {
        match render::view() {
            Some(v) => {
                let hit = viewport::hit_test_at(&v, x, y, &lanes.unwrap_or_default());
                HitInfo {
                    sample: hit.sample.round(),
                    cursor: hit.cursor.map(|k| k as f64),
                    y_cursor: hit.y_cursor.map(|(k, _)| k as f64),
                    channel: hit.lane.map(|(l, _)| l.channel),
                    volts: hit.lane.map(|(_, v)| v),
                }
            }
            None => HitInfo::default(),
        }
    }

    /// Shows samples `start` to `end`.
    pub async fn show_region(this: Instance<Self>, start: f64, end: f64) -> Result<ViewState, JsError> {
        let _ = this;
        let (start, end) = (sample_arg(start, "start")?, sample_arg(end, "end")?);
        view(api::show_region(start, end).await).await
    }

    /// Sets the scale (seconds per pixel) and the left edge (pixels): pans
    /// and zooms to an exact place.
    pub async fn set_scale_offset(this: Instance<Self>, scale: f64, offset: f64) -> Result<ViewState, JsError> {
        let _ = this;
        if !offset.is_finite() || offset.abs() > 9.0e15 {
            return Err(PxError::invalid("`offset` is out of range").into());
        }
        view(api::set_scale_offset(scale, offset.round() as i64).await).await
    }

    // ---- cursors and measurements ----

    /// Adds a time cursor at `sample`; its key.
    pub async fn add_cursor(this: Instance<Self>, sample: f64) -> Result<f64, JsError> {
        let _ = this;
        let key = api::add_cursor(sample_arg(sample, "sample")?).await?;
        settle(only(false, false, false, true, false)).await?;
        Ok(key as f64)
    }

    /// Moves cursor `key` to `sample`.
    pub async fn move_cursor(this: Instance<Self>, key: f64, sample: f64) -> Result<ViewState, JsError> {
        let _ = this;
        let (key, sample) = (sample_arg(key, "key")?, sample_arg(sample, "sample")?);
        view(api::move_cursor(key, sample).await).await
    }

    /// Removes cursor `key`.
    pub async fn remove_cursor(this: Instance<Self>, key: f64) -> Result<ViewState, JsError> {
        let _ = this;
        view(api::remove_cursor(sample_arg(key, "key")?).await).await
    }

    /// Removes every cursor.
    pub async fn clear_cursors(this: Instance<Self>) -> Result<ViewState, JsError> {
        let _ = this;
        view(api::clear_cursors().await).await
    }

    /// Adds a Y (voltage) cursor on analog or oscilloscope channel `channel`
    /// at `volts`; its key. Cleared by a device, mode or capture change.
    pub async fn add_y_cursor(this: Instance<Self>, channel: i32, volts: f64) -> Result<f64, JsError> {
        let _ = this;
        let key = api::add_y_cursor(channel, volts).await?;
        settle(only(false, false, false, true, false)).await?;
        Ok(key as f64)
    }

    /// Moves Y cursor `key` to `volts`.
    pub async fn move_y_cursor(this: Instance<Self>, key: f64, volts: f64) -> Result<ViewState, JsError> {
        let _ = this;
        view(api::move_y_cursor(sample_arg(key, "key")?, volts).await).await
    }

    /// Removes Y cursor `key`.
    pub async fn remove_y_cursor(this: Instance<Self>, key: f64) -> Result<ViewState, JsError> {
        let _ = this;
        view(api::remove_y_cursor(sample_arg(key, "key")?).await).await
    }

    /// Removes every Y cursor.
    pub async fn clear_y_cursors(this: Instance<Self>) -> Result<ViewState, JsError> {
        let _ = this;
        view(api::clear_y_cursors().await).await
    }

    /// Measures the pulse on channel `channel` around `sample`
    /// (`measurements`).
    pub async fn set_measure_point(this: Instance<Self>, channel: i32, sample: f64) -> Result<ViewState, JsError> {
        let _ = this;
        view(api::set_measure_point(channel, sample_arg(sample, "sample")?).await).await
    }

    /// Stops measuring.
    pub async fn clear_measure_point(this: Instance<Self>) -> Result<ViewState, JsError> {
        let _ = this;
        view(api::clear_measure_point().await).await
    }

    /// The pulse measurements at the measure point (width, period,
    /// frequency, duty); empty without one.
    pub async fn measurements(this: Instance<Self>) -> Result<Vec<crate::model::Measurement>, JsError> {
        let _ = this;
        Ok(api::measurements().await?)
    }

    /// The pulse of logic channel `channel` around `sample`: its edges and
    /// width, period, frequency and duty (PXTOOL's hover measure). Keeps no
    /// state, unlike the measure point; `valid` is false off the data.
    pub async fn pulse_at(this: Instance<Self>, channel: i32, sample: f64) -> Result<crate::model::Pulse, JsError> {
        let _ = this;
        Ok(api::pulse_at(channel, sample_arg(sample, "sample")?).await?)
    }
    /// The rising and falling edges of logic channel `channel` between two
    /// samples, in either order (the Measure panel's Edges). `valid` is false
    /// when the channel has no data up to the later sample.
    pub async fn count_edges(this: Instance<Self>, channel: i32, start: f64, end: f64) -> Result<crate::model::EdgeCount, JsError> {
        let _ = this;
        Ok(api::count_edges(channel, sample_arg(start, "start")?, sample_arg(end, "end")?).await?)
    }
    // ---- decoders ----

    /// Adds a decoder; its instance id. It decodes the current data and
    /// every capture after.
    pub async fn add_decoder(this: Instance<Self>, spec: DecoderSpec) -> Result<String, JsError> {
        let _ = this;
        let id = api::add_decoder(spec).await?;
        settle(only(true, false, false, false, true)).await?;
        Ok(id)
    }

    /// Changes decoder `instanceId`'s channels and options. It keeps its
    /// instance id and its place in the order, and decodes again. `spec.id`
    /// is ignored (a decoder keeps its protocol); options `spec` leaves out
    /// keep their value; the channels are replaced by `spec.channels`.
    pub async fn update_decoder(this: Instance<Self>, instance_id: String, spec: DecoderSpec) -> Result<(), JsError> {
        let _ = this;
        api::update_decoder(instance_id, spec).await?;
        settle(only(true, false, false, false, true)).await?;
        Ok(())
    }

    /// Removes decoder `instanceId`.
    pub async fn remove_decoder(this: Instance<Self>, instance_id: String) -> Result<(), JsError> {
        let _ = this;
        api::remove_decoder(instance_id).await?;
        settle(only(true, false, false, false, true)).await?;
        Ok(())
    }

    /// Removes the stacked layer `index` of decoder `instanceId` (0 is the
    /// first above the decoder) and the layers above it, which read its
    /// output. It decodes again. Rejects with `invalidRequest` for a layer it
    /// does not have and `captureInProgress` while capturing.
    pub async fn remove_stacked_decoder(this: Instance<Self>, instance_id: String, index: f64) -> Result<(), JsError> {
        let _ = this;
        if !(index >= 0.0 && index.fract() == 0.0 && index < 1000.0) {
            return Err(PxError::invalid("`index` is a layer number").into());
        }
        api::remove_stacked_decoder(instance_id, index as u32).await?;
        settle(only(true, false, false, false, true)).await?;
        Ok(())
    }
    /// Sets options of the stacked layer `index` of decoder `instanceId` (0
    /// is the first above the decoder), in the shape of `DecoderSpec.options`;
    /// options left out keep their value. It decodes again. Rejects with
    /// `invalidRequest` for a layer it does not have or an option or value
    /// the layer's decoder does not take, and `captureInProgress` while
    /// capturing.
    pub async fn update_stacked_decoder(
        this: Instance<Self>,
        instance_id: String,
        index: f64,
        options: BTreeMap<String, JsonValue>,
    ) -> Result<(), JsError> {
        let _ = this;
        if !(index >= 0.0 && index.fract() == 0.0 && index < 1000.0) {
            return Err(PxError::invalid("`index` is a layer number").into());
        }
        api::update_stacked_decoder(instance_id, index as u32, options).await?;
        settle(only(true, false, false, false, true)).await?;
        Ok(())
    }
    /// Shows or hides lane `lane` (`DecoderLane.index`) of decoder
    /// `instanceId` on the waveform. Rejects with `invalidRequest` for a lane
    /// it does not have.
    pub async fn set_decoder_lane_shown(
        this: Instance<Self>,
        instance_id: String,
        lane: f64,
        shown: bool,
    ) -> Result<(), JsError> {
        let _ = this;
        if !(lane >= 0.0 && lane.fract() == 0.0 && lane < 100000.0) {
            return Err(PxError::invalid("`lane` is a lane index").into());
        }
        api::set_decoder_lane_shown(instance_id, lane as i32, shown).await?;
        settle(only(true, false, false, false, true)).await?;
        Ok(())
    }
    /// Shows or hides the rows of layer `layer` of decoder `instanceId` on
    /// the waveform (0 is the decoder, 1.. its stacked decoders; PXTOOL draws
    /// a hidden layer as one empty row). Rejects with `invalidRequest` for a
    /// layer it does not have.
    pub async fn set_decoder_layer_shown(
        this: Instance<Self>,
        instance_id: String,
        layer: f64,
        shown: bool,
    ) -> Result<(), JsError> {
        let _ = this;
        if !(layer >= 0.0 && layer.fract() == 0.0 && layer < 1000.0) {
            return Err(PxError::invalid("`layer` is a layer number").into());
        }
        api::set_decoder_layer_shown(instance_id, layer as u32, shown).await?;
        settle(only(true, false, false, false, true)).await?;
        Ok(())
    }
    /// Decodes samples `start` to `end` (both) of the capture only, or the
    /// whole capture when both are `null`. It decodes again. Rejects with
    /// `invalidRequest` when `start` is after `end` or `end` is after the
    /// data, `invalidState` without a capture and `captureInProgress` while
    /// capturing.
    pub async fn set_decode_range(
        this: Instance<Self>,
        instance_id: String,
        start: Option<f64>,
        end: Option<f64>,
    ) -> Result<(), JsError> {
        let _ = this;
        let range = match (start, end) {
            (None, None) => None,
            (Some(start), Some(end)) => Some((sample_arg(start, "start")?, sample_arg(end, "end")?)),
            _ => return Err(PxError::invalid("`start` and `end` are both numbers or both null").into()),
        };
        api::set_decode_range(instance_id, range).await?;
        settle(only(true, false, false, false, true)).await?;
        Ok(())
    }
    /// How the numbers in decoder `instanceId`'s annotations read: `"hex"`,
    /// `"dec"`, `"oct"`, `"bin"` or `"ascii"`. It changes the text of
    /// numeric annotations (`DecoderState.numeric`).
    pub async fn set_annotation_format(this: Instance<Self>, instance_id: String, format: String) -> Result<(), JsError> {
        let _ = this;
        api::set_annotation_format(instance_id, format).await?;
        settle(only(true, false, false, false, true)).await?;
        Ok(())
    }
    /// The annotations of a decoder with the keyword in one of their texts,
    /// in time order (see `AnnotationSearchQuery`). Rejects with
    /// `decoderNotFound`, and `invalidRequest` for an empty keyword.
    pub async fn search_annotations(this: Instance<Self>, query: AnnotationSearchQuery) -> Result<AnnotationSearchResult, JsError> {
        let _ = this;
        Ok(api::search_annotations(query).await?)
    }
    /// Restores decoders from a session file's `decoders` JSON (PXTOOL's
    /// format; legacy ids such as `"0:uart"` resolve to the C decoders).
    pub async fn load_decoders(this: Instance<Self>, json: String) -> Result<Vec<DecoderLoadResult>, JsError> {
        let _ = this;
        let results = api::load_decoders(json).await?;
        global::<LastLoad>().set(LastLoad(results.clone()));
        settle(only(true, false, false, false, true)).await?;
        Ok(results)
    }

    /// How the decoders of the last `App.openFile` or `loadDecoders` were
    /// restored.
    pub async fn load_results(this: Instance<Self>) -> Vec<DecoderLoadResult> {
        let _ = this;
        global::<LastLoad>().get_untracked().0
    }

    /// Resolves with the decoders' states once none is running (rejects
    /// after `timeoutMs`, 5 minutes when left out).
    pub async fn wait_for_decoders(this: Instance<Self>, timeout_ms: Option<f64>) -> Result<Vec<DecoderState>, JsError> {
        let _ = this;
        let states = api::wait_for_decoders(timeout(timeout_ms)).await?;
        settle(only(true, false, false, false, true)).await?;
        Ok(states)
    }

    /// A page of a decoder's annotations (for a virtualized table).
    pub async fn annotations(this: Instance<Self>, query: AnnotationQuery) -> Result<AnnotationPage, JsError> {
        let _ = this;
        Ok(api::annotations(query).await?)
    }

    // ---- files ----

    /// Writes the session's configuration (device, collect mode, options,
    /// channels, trigger, decoders) to a `.dsc` file at `path`.
    pub async fn store_config(this: Instance<Self>, path: String) -> Result<(), JsError> {
        let _ = this;
        api::store_config(path).await?;
        Ok(())
    }

    /// Applies the `.dsc` file at `path` to the session. Rejects with
    /// `loadFailed` for a missing file, `invalidRequest` for a file that is
    /// not a configuration or is older than version 2, `invalidState` for
    /// another device or mode, `captureInProgress` while capturing. Parts that
    /// do not fit come back in `skipped`; the decoders are also in `loadResults`.
    pub async fn load_config(this: Instance<Self>, path: String) -> Result<ConfigLoadResult, JsError> {
        let _ = this;
        let result = api::load_config(path).await?;
        global::<LastLoad>().set(LastLoad(result.decoders.clone()));
        settle(DEVICE_CHANGE).await?;
        Ok(result)
    }

    /// Resets the session to the driver's defaults: its shipped profile when
    /// there is one, else decoders removed, channels on and named by index,
    /// and the default logic trigger.
    pub async fn default_config(this: Instance<Self>) -> Result<ConfigLoadResult, JsError> {
        let _ = this;
        let result = api::default_config().await?;
        global::<LastLoad>().set(LastLoad(result.decoders.clone()));
        settle(DEVICE_CHANGE).await?;
        Ok(result)
    }

    /// Saves the session (data and decoders) to `path`; `onProgress` hears
    /// the progress from 0 to 1.
    pub async fn save(
        this: Instance<Self>,
        path: String,
        #[args(progress)] on_progress: Option<Callback<f64>>,
    ) -> Result<(), JsError> {
        let _ = this;
        api::save(path, progress(on_progress)).await?;
        Ok(())
    }

    /// Exports the data; `onProgress` hears the progress from 0 to 1.
    pub async fn export(
        this: Instance<Self>,
        options: ExportOptions,
        #[args(progress)] on_progress: Option<Callback<f64>>,
    ) -> Result<(), JsError> {
        let _ = this;
        api::export(options, progress(on_progress)).await?;
        Ok(())
    }

    /// Writes a decoder's annotation rows to a file, one column per row and
    /// one line per start sample (`Id,Time[ns],<rows>`, PXTOOL's protocol
    /// list). Rejects `decoderNotFound`, `noData` (no annotations),
    /// `invalidRequest` (a row the decoder has not) and `sessionBusy` (still
    /// decoding); `cancelTransfer` stops it with `cancelled` and no file.
    pub async fn export_protocol(
        this: Instance<Self>,
        options: ProtocolExportOptions,
        #[args(progress)] on_progress: Option<Callback<f64>>,
    ) -> Result<(), JsError> {
        let _ = this;
        api::export_protocol(options, progress(on_progress)).await?;
        Ok(())
    }
    /// Stops the running save, export or protocol list export and removes
    /// the partly written file. Its `save` or `export` call then rejects with the code
    /// `cancelled`. Does nothing when none runs.
    pub async fn cancel_transfer(this: Instance<Self>) -> Result<(), JsError> {
        let _ = this;
        api::cancel_store().await?;
        Ok(())
    }
}

fn timeout(ms: Option<f64>) -> u64 {
    match ms {
        Some(ms) if ms.is_finite() && ms > 0.0 => ms.min(86_400_000.0) as u64,
        _ => 300_000,
    }
}

fn progress(listener: Option<Callback<f64>>) -> impl FnMut(f64) {
    move |p| {
        if let Some(listener) = &listener {
            listener.post(p);
        }
    }
}

async fn view(result: Result<ViewState, PxError>) -> Result<ViewState, JsError> {
    let state = result?;
    pump::ensure();
    if global::<ViewState>().with_untracked(|old| *old != state) {
        global::<ViewState>().set(state.clone());
    }
    Ok(state)
}
