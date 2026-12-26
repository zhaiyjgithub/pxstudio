//! The C++ ↔ Rust boundary (`cxx`). The C++ side is a thin adapter over
//! pxcore's service layer (`cpp/bridge.{h,cpp}`); nothing of pxcore's
//! internals crosses it, only these plain structs.
//!
//! Threading: `init_core`, `exec_core` and every query or command run on
//! the core thread (the one that owns the `pv::util::EventLoop`). `wake_core`,
//! `store_wait` and the `render_*` queries may be called from any thread;
//! the `render_*` ones answer "busy" rather than wait for the core thread
//! (see `crate::render`). The C++ side calls
//! `core_push_event` from whichever thread a core callback fires on.
//!
//! Errors: a failing call throws `"<pv::api::ErrorCode>\x1f<message>"`,
//! which [`crate::error::PxError::from_cxx`] turns back into a `PxError`.

use crate::{
    core::{core_drain_jobs, core_push_event},
    log::core_line,
    render::core_view_published,
};

#[cxx::bridge(namespace = "pxbridge")]
pub mod ffi {
    /// Where the core finds its runtime files.
    struct CoreOptions {
        /// The folder whose `c_decoders/` holds the C decoder plugins.
        lib_dir: String,
        /// `core/resources`: demo data (`demo/`) and firmware (`res/`).
        resource_dir: String,
    }

    /// What a core callback reports. Events carry no state: the pump reads
    /// the state it needs after a batch of them.
    #[derive(Debug)]
    enum EventKind {
        /// A session message (`DSV_MSG_*` in `code`): capture start/end,
        /// device changes, end of data.
        CoreMessage,
        /// New data in the snapshot (high frequency during a capture).
        DataUpdated,
        /// Bytes received so far in `value` (high frequency).
        ReceivedLength,
        /// The trigger fired at sample `value`.
        TriggerReceived,
        FrameBegan,
        FrameEnded,
        /// The signal list changed (device, mode, channels).
        SignalsChanged,
        /// The session failed (`code`: `SigSession::error_state`).
        SessionError,
        /// Every running decoder finished.
        DecodeDone,
        /// A message for the user: `code` is the level (0 info, 1 warning,
        /// 2 error), `text` the message.
        Message,
        /// Viewport, cursors or measure point changed.
        ViewChanged,
        /// Repeat mode waits: `value` is the percentage of the hold.
        RepeatHold,
        /// The trigger settings changed.
        TriggerChanged,
        /// An oscilloscope or analog channel's vertical settings changed.
        ProbesChanged,
        /// A session was created, closed or activated, or one in the
        /// background changed (its running state, data).
        SessionsChanged,
        /// Math, FFT or Lissajous settings changed.
        FunctionsChanged,
    }

    #[derive(Debug, Clone)]
    struct CoreEvent {
        kind: EventKind,
        code: i64,
        value: u64,
        text: String,
    }

    /// A device libsigrok lists.
    #[derive(Debug, Clone)]
    struct DeviceEntry {
        id: String,
        name: String,
        active: bool,
    }

    /// A session of the app (one tab).
    #[derive(Debug, Clone)]
    struct SessionRaw {
        id: i32,
        /// The tab's name: the file's name, else the device's.
        title: String,
        /// `"device"` or `"file"`.
        kind: String,
        device_name: String,
        /// The file's path; empty for a device.
        path: String,
        active: bool,
        running: bool,
        have_data: bool,
    }
    /// A session just created, and the decoders restored from its file.
    #[derive(Debug, Clone)]
    struct SessionCreateRaw {
        id: i32,
        decoders: Vec<DecoderLoadRaw>,
    }
    /// A part of a session configuration that was not applied.
    #[derive(Debug, Clone)]
    struct ConfigSkipRaw {
        section: String,
        reason: String,
    }
    /// What a session configuration load applied and skipped.
    #[derive(Debug, Clone)]
    struct ConfigLoadRaw {
        applied: Vec<String>,
        skipped: Vec<ConfigSkipRaw>,
        decoders: Vec<DecoderLoadRaw>,
    }
    /// The open device.
    #[derive(Debug, Clone)]
    struct DeviceDetail {
        id: String,
        name: String,
        driver: String,
        path: String,
        is_demo: bool,
        is_file: bool,
        is_hardware: bool,
        /// `pv::api::WorkMode`.
        work_mode: i32,
    }

    #[derive(Debug, Clone)]
    struct CaptureRaw {
        /// `pv::api::CaptureState`.
        state: i32,
        /// 0..1.
        progress: f64,
        triggered: bool,
        instant: bool,
        have_data: bool,
        decoding: bool,
        samples: u64,
        sample_rate: u64,
        received_bytes: u64,
        /// 0 none, 1 waiting, 2 triggered, 3 auto (DSO).
        trigger_phase: i32,
        captures: u64,
    }

    #[derive(Debug, Clone)]
    struct SampleConfigRaw {
        sample_rate: u64,
        sample_limit: u64,
        sample_rates: Vec<u64>,
        /// The sample counts the device can capture, ascending.
        sample_depths: Vec<u64>,
        /// The most samples the hardware holds; 0 when unknown.
        hardware_depth: u64,
        /// The time per division in ns (oscilloscope; 0 otherwise).
        timebase_ns: u64,
        /// The times per division the oscilloscope offers, longest first, in ns.
        timebases: Vec<u64>,
        /// `pv::api::WorkMode`.
        work_mode: i32,
        work_modes: Vec<i32>,
        /// `pv::api::CollectMode`.
        collect_mode: i32,
        /// Seconds between repeated captures.
        repeat_interval: f64,
        /// The interval is fixed (demo, stream mode): no choice to offer.
        repeat_fixed: bool,
        /// The demo's pattern; empty for other devices.
        pattern: String,
        patterns: Vec<String>,
    }

    /// One device option (`SR_CONF_DEVICE_OPTIONS`).
    #[derive(Debug, Clone)]
    struct DeviceOptionRaw {
        id: String,
        key: i32,
        label: String,
        /// 0 bool, 1 choice, 2 number.
        kind: i32,
        bool_value: bool,
        number_value: f64,
        choice_value: String,
        choice_ids: Vec<String>,
        choice_labels: Vec<String>,
        has_range: bool,
        min: f64,
        max: f64,
        step: f64,
        decimals: i32,
        unit: String,
        locked: bool,
    }

    /// An oscilloscope or analog channel's vertical settings.
    #[derive(Debug, Clone)]
    struct ChannelConfigRaw {
        index: i32,
        /// libsigrok's channel type: 10001 dso, 10002 analog.
        kind: i32,
        enabled: bool,
        /// Volts per division in mV, and the steps the device offers.
        vdiv: u64,
        vdivs: Vec<u64>,
        /// The zero line in the device's offset counts, and their range.
        offset: i32,
        offset_min: i32,
        offset_max: i32,
        /// 0 DC, 1 AC, 2 GND, and the ones the device offers.
        coupling: i32,
        couplings: Vec<i32>,
        /// The probe attenuation, and the ones offered.
        factor: u64,
        factors: Vec<u64>,
        /// An auto set is running on this channel.
        auto_set: bool,
    }

    /// The math channel: two oscilloscope channels combined.
    #[derive(Debug, Clone)]
    struct MathStateRaw {
        /// Oscilloscope mode with two enabled channels.
        available: bool,
        enabled: bool,
        /// 0 add, 1 subtract, 2 multiply, 3 divide.
        op: i32,
        source1: i32,
        source2: i32,
        /// The enabled oscilloscope channels' indexes.
        sources: Vec<i32>,
        /// Per division in thousandths of `unit`, and the steps offered.
        vdiv: u64,
        vdivs: Vec<u64>,
        unit: String,
        /// The zero line from the bottom of the lane, 0 to 1.
        zero: f64,
    }
    /// The FFT spectrum of one oscilloscope channel.
    #[derive(Debug, Clone)]
    struct FftStateRaw {
        /// Oscilloscope mode with an enabled channel (and a sample limit the
        /// FFT lengths fit in).
        available: bool,
        enabled: bool,
        /// The channel the options belong to (the enabled one).
        source: i32,
        /// The enabled oscilloscope channels' indexes.
        sources: Vec<i32>,
        length: u64,
        lengths: Vec<u64>,
        interval: i32,
        intervals: Vec<i32>,
        /// 0 Rectangle, 1 Hann, 2 Hamming, 3 Blackman, 4 Flat_top.
        window: i32,
        dc_ignored: bool,
        /// 0 Linear RMS, 1 DBV RMS.
        y_mode: i32,
        dbv_range: i32,
        dbv_ranges: Vec<i32>,
        /// The visible fraction of the spectrum and its left edge, 0 to 1.
        scale: f64,
        offset: f64,
        /// Frequency step of one bin and the highest frequency, in Hz.
        bin_hz: f64,
        nyquist_hz: f64,
    }
    /// The Lissajous (XY) plot of two oscilloscope channels.
    #[derive(Debug, Clone)]
    struct XyStateRaw {
        /// Oscilloscope mode with two enabled channels.
        available: bool,
        enabled: bool,
        x: i32,
        y: i32,
        /// Share of the capture plotted, `percent_min` to 100.
        percent: i32,
        percent_min: i32,
        /// The enabled oscilloscope channels' indexes.
        sources: Vec<i32>,
    }
    /// The functions of oscilloscope mode (`functions_state`).
    #[derive(Debug, Clone)]
    struct FunctionStateRaw {
        math: MathStateRaw,
        fft: FftStateRaw,
        xy: XyStateRaw,
    }
    /// One automatic measurement of an oscilloscope channel.
    #[derive(Debug, Clone)]
    struct DsoMeasurementRaw {
        channel: i32,
        /// `DSO_MEASURE_TYPE` (1 to 20).
        kind: i32,
        valid: bool,
        /// Volts, seconds, hertz, percent or a count.
        value: f64,
    }

    #[derive(Debug, Clone)]
    struct TraceRaw {
        index: i32,
        /// The name shown: typed, else the one a decoder gives, else the driver's.
        name: String,
        /// The typed name, else the driver's.
        base_name: String,
        /// Whether `base_name` was typed (or came from a file).
        custom: bool,
        /// libsigrok's channel type: 10000 logic, 10001 dso, 10002 analog.
        kind: i32,
        enabled: bool,
        /// 0xRRGGBBAA.
        color: u32,
    }

    #[derive(Debug, Clone)]
    struct CursorRaw {
        key: u64,
        sample: u64,
    }

    #[derive(Debug, Clone)]
    struct ViewRaw {
        width: i32,
        /// Seconds per pixel.
        scale: f64,
        /// Left edge in pixels.
        offset: i64,
        samples_per_pixel: f64,
        offset_samples: f64,
        max_scale: f64,
        trig_index: i64,
        cursors: Vec<CursorRaw>,
        measure_valid: bool,
        measure_channel: i32,
        measure_sample: u64,
    }

    #[derive(Debug, Clone)]
    struct EdgeCountRaw {
        valid: bool,
        rising: u64,
        falling: u64,
    }
    /// One run of a logic channel: the level that starts at `sample`.
    #[derive(Debug, Clone)]
    struct LogicRunRaw {
        sample: u64,
        level: bool,
    }
    /// A page of a logic channel's runs.
    #[derive(Debug, Clone)]
    struct LogicRunsRaw {
        runs: Vec<LogicRunRaw>,
        /// An edge follows the last run, at `next_sample`.
        more: bool,
        next_sample: u64,
        sample_count: u64,
        samplerate: f64,
    }
    /// An analog or oscilloscope channel in blocks of `step` samples.
    #[derive(Debug, Clone)]
    struct AnalogBlockRaw {
        /// 1 oscilloscope (mV), 2 analog.
        kind: i32,
        sample_count: u64,
        samplerate: f64,
        step: u64,
        min: Vec<f64>,
        max: Vec<f64>,
        avg: Vec<f64>,
    }
    /// The display options the core acts on.
    #[derive(Debug, Clone)]
    struct DisplayOptionsRaw {
        auto_scroll: bool,
        trig_pos_middle: bool,
        used_abort_data: bool,
    }

    #[derive(Debug, Clone)]
    struct MeasurementRaw {
        kind: i32,
        value: f64,
        unit: String,
        valid: bool,
    }

    #[derive(Debug, Clone)]
    struct DecoderChannelRaw {
        id: String,
        name: String,
        desc: String,
        optional: bool,
    }

    #[derive(Debug, Clone)]
    struct DecoderDescRaw {
        id: String,
        name: String,
        long_name: String,
        channels: Vec<DecoderChannelRaw>,
        /// `SessionService::get_decoder_options`'s JSON.
        options_json: String,
        /// What it reads (`"logic"`, or the output of the decoder under it).
        inputs: Vec<String>,
        /// What it passes on to a decoder stacked on it.
        outputs: Vec<String>,
    }

    #[derive(Debug, Clone)]
    struct KeyValue {
        key: String,
        value: String,
    }

    #[derive(Debug, Clone)]
    struct ChannelBinding {
        channel: String,
        index: i32,
    }

    #[derive(Debug, Clone)]
    struct RowRaw {
        index: i32,
        title: String,
        count: u64,
    }

    /// A decoder's row on the waveform (PXTOOL's gshow rows), every layer's.
    #[derive(Debug, Clone)]
    struct LaneRaw {
        index: i32,
        /// 0 is the decoder, 1.. its stacked decoders.
        layer: i32,
        title: String,
        shown: bool,
        count: u64,
    }

    #[derive(Debug, Clone)]
    struct StackedRaw {
        decoder_id: String,
        name: String,
        options_json: String,
        shown: bool,
    }
    #[derive(Debug, Clone)]
    struct DecoderRaw {
        instance_id: String,
        decoder_id: String,
        name: String,
        running: bool,
        progress: i32,
        error: String,
        /// The decode ran out of memory.
        out_of_memory: bool,
        missing_channels: bool,
        /// The channels it runs with (channel id, index).
        channels: Vec<ChannelBinding>,
        /// The option values it runs with, as a JSON object.
        options_json: String,
        rows: Vec<RowRaw>,
        /// The decoders stacked on it, bottom first.
        stack: Vec<StackedRaw>,
        /// Its own rows are drawn on the waveform.
        shown: bool,
        lanes: Vec<LaneRaw>,
        has_range: bool,
        range_start: u64,
        range_end: u64,
        /// `hex`, `dec`, `oct`, `bin` or `ascii`.
        format: String,
        numeric: bool,
    }

    #[derive(Debug, Clone)]
    struct AnnotationRaw {
        row: i32,
        start: u64,
        end: u64,
        ann_class: i32,
        texts: Vec<String>,
    }

    #[derive(Debug, Clone)]
    struct AnnotationPageRaw {
        total: u64,
        items: Vec<AnnotationRaw>,
    }

    #[derive(Debug, Clone)]
    struct AnnotationSearchRaw {
        count: u64,
        truncated: bool,
        items: Vec<AnnotationRaw>,
        /// Where each item is in the list of the same scope: by start
        /// sample over every row, or in row order for one row.
        positions: Vec<u64>,
    }
    #[derive(Debug, Clone)]
    struct DecoderLoadRaw {
        saved_id: String,
        resolved_id: String,
        instance_id: String,
        missing_channels: bool,
        error: String,
    }

    /// An output module's own option (`sr_option`).
    #[derive(Debug, Clone)]
    struct ExportOptionRaw {
        id: String,
        name: String,
        description: String,
        /// 0 bool, 1 choice, 2 number, 3 text.
        kind: i32,
        bool_default: bool,
        number_default: f64,
        text_default: String,
        choice_ids: Vec<String>,
    }
    #[derive(Debug, Clone)]
    struct ExportFormatRaw {
        id: String,
        description: String,
        extensions: Vec<String>,
        logic: bool,
        analog: bool,
        options: Vec<ExportOptionRaw>,
    }
    /// An input module (`sr_input_module`) and its options, edited as
    /// PXTOOL does: listed values are a choice, a 64-bit integer is text.
    #[derive(Debug, Clone)]
    struct ImportFormatRaw {
        id: String,
        description: String,
        extensions: Vec<String>,
        options: Vec<ExportOptionRaw>,
    }
    /// The format a file is read as and the option values preset for it.
    #[derive(Debug, Clone)]
    struct ImportPlanRaw {
        format_id: String,
        options: Vec<ExportOptionValueRaw>,
    }
    /// A value for one export option; the field of its `kind` is read.
    #[derive(Debug, Clone)]
    struct ExportOptionValueRaw {
        id: String,
        /// 0 bool, 2 number, 3 text (a choice is text).
        kind: i32,
        bool_value: bool,
        number_value: f64,
        text_value: String,
    }
    /// What an export is limited to; the `has_` fields say which are set.
    #[derive(Debug, Clone)]
    struct ExportRequestRaw {
        has_range: bool,
        start: f64,
        end: f64,
        has_channels: bool,
        channels: Vec<i32>,
        has_original: bool,
        original: bool,
        options: Vec<ExportOptionValueRaw>,
    }

    #[derive(Debug, Clone)]
    struct StoreProgressRaw {
        busy: bool,
        written: u64,
        total: u64,
    }

    /// What the view data holds (a render query).
    #[derive(Debug, Clone)]
    struct DataInfoRaw {
        /// 0 ok, 1 busy (the core is dispatching), 2 no data.
        status: i32,
        logic_samples: u64,
        samplerate: f64,
    }

    /// A logic channel per column (a render query).
    #[derive(Debug, Clone)]
    struct LogicColumnsRaw {
        /// 0 ok, 1 busy, 2 no data.
        status: i32,
        /// The level at the first sample shown.
        first_level: bool,
        /// Samples in the view data.
        sample_count: u64,
        /// One byte per column: bit 0 the level at its end, bit 1 an edge
        /// inside it, bit 2 it has data.
        columns: Vec<u8>,
    }

    /// An analog or DSO channel per column (a render query): the lowest
    /// and highest value in each, as fractions of the channel's range
    /// (0 at the bottom); NaN where a column has no data.
    #[derive(Debug, Clone)]
    struct AnalogColumnsRaw {
        /// 0 ok, 1 busy, 2 no data.
        status: i32,
        sample_count: u64,
        min: Vec<f32>,
        max: Vec<f32>,
    }

    /// The math channel per column (a render query): the lowest and highest
    /// value in each as fractions of the lane (0 at the bottom), `zero` the
    /// zero line's fraction; NaN where a column has no data.
    #[derive(Debug, Clone)]
    struct MathColumnsRaw {
        /// 0 ok, 1 busy, 2 no data.
        status: i32,
        sample_count: u64,
        zero: f32,
        min: Vec<f32>,
        max: Vec<f32>,
    }
    /// The spectrum per column (a render query): the lowest and highest bin
    /// magnitude in each (volts, linear), NaN where a column has no bin.
    #[derive(Debug, Clone)]
    struct SpectrumRaw {
        /// 0 ok, 1 busy, 2 no data.
        status: i32,
        min: Vec<f32>,
        max: Vec<f32>,
        /// Full scale of the linear axis, in volts.
        vmax: f64,
        y_mode: i32,
        dbv_range: i32,
        nyquist_hz: f64,
        bin_hz: f64,
        offset: f64,
        scale: f64,
        dc_ignored: bool,
        /// The first visible bin (fractional) and the bins one column spans.
        first_bin: f64,
        bins_per_column: f64,
    }
    /// The XY plot's points (a render query): `x, y` byte pairs.
    #[derive(Debug, Clone)]
    struct XyPointsRaw {
        /// 0 ok, 1 busy, 2 no data.
        status: i32,
        points: Vec<u8>,
    }
    /// An annotation, or a run of annotations narrower than a column.
    #[derive(Debug, Clone)]
    struct AnnSpanRaw {
        start: u64,
        end: u64,
        ann_class: i32,
        /// Annotations narrower than a column, drawn as one block.
        dense: bool,
        /// Long to short; empty when `dense`.
        texts: Vec<String>,
    }

    /// A logic channel a decoder of the stack reads, and the decoder's type
    /// for it (`srd_channel.type`: PXTOOL's mark kind and annotation match).
    #[derive(Debug, Clone)]
    struct AnnProbeRaw {
        channel: i32,
        kind: i32,
    }

    #[derive(Debug, Clone)]
    struct AnnSpansRaw {
        /// 0 ok, 1 busy, 2 no such decoder or row.
        status: i32,
        spans: Vec<AnnSpanRaw>,
        /// The row's shortest (not counting instants) and longest
        /// annotation, in samples (PXTOOL's get_min/max_annotation).
        min_len: u64,
        max_len: u64,
        /// Every channel the decoder stack is bound to.
        probes: Vec<AnnProbeRaw>,
    }

    /// The pulse of a logic channel around a sample (PXTOOL's hover measure).
    #[derive(Debug, Clone)]
    struct PulseRaw {
        valid: bool,
        period_valid: bool,
        /// The edge before the sample, the next edge, the one after (samples).
        start: u64,
        mid: u64,
        end: u64,
        width: f64,
        period: f64,
        frequency: f64,
        duty: f64,
    }

    /// One stage of an advanced trigger.
    #[derive(Debug, Clone)]
    struct TriggerStageRaw {
        /// One symbol per channel (channel 0 first): `0 1 X R F C`.
        value0: String,
        value1: String,
        inv0: bool,
        inv1: bool,
        /// 0 or, 1 and.
        logic: u8,
        contiguous: bool,
        count: u32,
    }

    #[derive(Debug, Clone)]
    struct GlitchChannelRaw {
        index: i32,
        invert: bool,
        enabled: bool,
        /// Samples, 1 to 9999.
        threshold: u32,
        /// 0 both, 1 high only, 2 low only.
        mode: i32,
    }

    #[derive(Debug, Clone)]
    struct GlitchStateRaw {
        channels: Vec<GlitchChannelRaw>,
        applied: bool,
        regions: u64,
        /// 0 usable, 1 no data, 2 capturing, 3 loop capture, 4 not logic.
        block: i32,
    }

    #[derive(Debug, Clone)]
    struct LogicTriggerRaw {
        enabled: bool,
        /// Percent of the capture before the trigger.
        position: u32,
        /// 0 simple, 1 advanced, 2 serial.
        mode: i32,
        /// The simple trigger: one symbol per channel.
        simple: String,
        stages: Vec<TriggerStageRaw>,
        serial_start: String,
        serial_stop: String,
        serial_clock: String,
        serial_channel: i32,
        serial_data: String,
        serial_bits: u32,
    }

    #[derive(Debug, Clone)]
    struct DsoTriggerRaw {
        position: i32,
        /// `DSO_TRIGGER_AUTO` .. `DSO_TRIGGER_CH0O1`.
        source: i32,
        /// 0 rising, 1 falling.
        slope: i32,
        channel: i32,
        margin: i32,
        /// Nanoseconds.
        holdoff: u64,
        /// The level in mV at the probe input of `channel`; `level_min` and
        /// `level_max` are the levels it can take (read only).
        level: f64,
        level_min: f64,
        level_max: f64,
    }

    #[derive(Debug, Clone)]
    struct SearchRaw {
        hits: Vec<u64>,
        /// There are more matches than `limit`.
        truncated: bool,
    }

    #[derive(Debug, Clone)]
    struct TriggerCapsRaw {
        present: bool,
        editable: bool,
        logic: bool,
        dso: bool,
        advanced: bool,
        stream: bool,
        channels: u32,
        max_stages: u32,
        min_position: u32,
        max_position: u32,
        dso_fields: Vec<String>,
    }

    extern "Rust" {
        /// The view state changed (core thread): the renderer's mirror.
        fn core_view_published(view: ViewRaw);
        /// Runs the jobs Rust queued for the core thread.
        fn core_drain_jobs();
        /// Takes an event from a core callback (any thread).
        fn core_push_event(event: CoreEvent);
        /// A line of the core's xlog (any thread): its level (1 error to 5 detail),
        /// its domain (`sr` or `DSView`) and its message, as bytes.
        fn core_line(level: i32, domain: &[u8], msg: &[u8]);
    }

    unsafe extern "C++" {
        include!("bridge.h");

        // ---- lifecycle ----
        fn init_core(options: &CoreOptions) -> Result<()>;
        fn exec_core() -> i32;
        fn wake_core();

        // ---- devices ----
        fn device_list() -> Vec<DeviceEntry>;
        fn current_device() -> DeviceDetail;
        fn open_device(id: &str) -> Result<()>;
        fn open_file(path: &str) -> Result<Vec<DecoderLoadRaw>>;
        fn store_config(path: &str) -> Result<()>;
        fn load_config(path: &str) -> Result<ConfigLoadRaw>;
        fn default_config() -> Result<ConfigLoadRaw>;
        // ---- sessions ----
        fn session_list() -> Vec<SessionRaw>;
        fn session_create(path: &str) -> Result<SessionCreateRaw>;
        fn session_activate(id: i32) -> Result<()>;
        fn session_close(id: i32) -> Result<()>;

        // ---- capture ----
        fn capture_status() -> CaptureRaw;
        fn start_capture(instant: bool) -> Result<()>;
        fn stop_capture() -> Result<()>;
        fn sample_config() -> SampleConfigRaw;
        fn set_sample_rate(rate: u64) -> Result<()>;
        fn set_sample_limit(limit: u64) -> Result<()>;
        fn set_timebase(ns: u64) -> Result<()>;
        fn set_work_mode(mode: i32) -> Result<()>;
        fn set_collect_mode(mode: i32) -> Result<()>;
        fn set_repeat_interval(seconds: f64) -> Result<()>;
        fn set_demo_pattern(pattern: &str) -> Result<()>;
        // ---- device options ----
        fn list_device_options() -> Vec<DeviceOptionRaw>;
        fn set_device_option(id: &str, given: i32, bool_value: bool, number_value: f64, choice_value: &str) -> Result<()>;

        // ---- traces ----
        fn traces() -> Vec<TraceRaw>;
        fn set_trace_name(index: i32, name: &str) -> Result<()>;
        fn set_trace_enabled(index: i32, enabled: bool) -> Result<()>;
        fn set_trace_color(index: i32, color: u32) -> Result<()>;

        // ---- channel configuration ----
        fn channel_configs() -> Vec<ChannelConfigRaw>;
        #[allow(clippy::too_many_arguments)]
        fn set_channel_config(
            index: i32,
            has_vdiv: bool,
            vdiv: u64,
            has_offset: bool,
            offset: i32,
            has_coupling: bool,
            coupling: i32,
            has_factor: bool,
            factor: u64,
        ) -> Result<()>;
        fn dso_auto_set(channel: i32) -> Result<()>;
        fn dso_measurements() -> Vec<DsoMeasurementRaw>;
        // ---- functions ----
        fn functions_state() -> FunctionStateRaw;
        #[allow(clippy::too_many_arguments)]
        fn set_math(
            has_enabled: bool,
            enabled: bool,
            has_op: bool,
            op: i32,
            has_sources: bool,
            source1: i32,
            source2: i32,
            has_vdiv: bool,
            vdiv: u64,
            has_zero: bool,
            zero: f64,
        ) -> Result<()>;
        #[allow(clippy::too_many_arguments)]
        fn set_fft(
            has_enabled: bool,
            enabled: bool,
            has_source: bool,
            source: i32,
            has_length: bool,
            length: u64,
            has_interval: bool,
            interval: i32,
            has_window: bool,
            window: i32,
            has_dc: bool,
            dc_ignored: bool,
            has_y_mode: bool,
            y_mode: i32,
            has_dbv: bool,
            dbv_range: i32,
        ) -> Result<()>;
        fn fft_zoom(steps: f64, anchor: f64) -> Result<()>;
        fn fft_pan(delta: f64) -> Result<()>;
        fn fft_zoom_fit() -> Result<()>;
        #[allow(clippy::too_many_arguments)]
        fn set_xy(
            has_enabled: bool,
            enabled: bool,
            has_x: bool,
            x: i32,
            has_y: bool,
            y: i32,
            has_percent: bool,
            percent: i32,
        ) -> Result<()>;

        // ---- view state ----
        fn view_state() -> ViewRaw;
        fn set_view_width(width: i32);
        fn view_zoom(steps: f64, anchor: i32);
        fn view_fit();
        fn view_show_region(start: u64, end: u64) -> Result<()>;
        fn view_set_scale_offset(scale: f64, offset: i64) -> Result<()>;
        fn add_cursor(sample: u64) -> Result<u64>;
        fn move_cursor(key: u64, sample: u64) -> Result<()>;
        fn remove_cursor(key: u64) -> Result<()>;
        fn clear_cursors();
        fn set_measure_point(channel: i32, sample: u64) -> Result<()>;
        fn clear_measure_point();
        fn measurements() -> Vec<MeasurementRaw>;
        fn pulse_at(channel: i32, sample: u64) -> PulseRaw;
        fn count_edges(channel: i32, start: u64, end: u64) -> Result<EdgeCountRaw>;
        fn logic_runs(channel: i32, start: u64, end: u64, max_runs: u64) -> Result<LogicRunsRaw>;
        fn analog_block(channel: i32, start: u64, end: u64, max_points: u64) -> Result<AnalogBlockRaw>;
        fn set_log_level(level: i32) -> Result<()>;
        fn display_options() -> DisplayOptionsRaw;
        fn set_display_options(auto_scroll: bool, trig_pos_middle: bool, used_abort_data: bool);

        // ---- decoders ----
        fn available_decoders() -> Vec<DecoderDescRaw>;
        fn add_decoder(
            id: &str,
            options: Vec<KeyValue>,
            channels: Vec<ChannelBinding>,
            label: &str,
            stack_on: &str,
        ) -> Result<String>;
        fn update_decoder(
            instance_id: &str,
            options: Vec<KeyValue>,
            channels: Vec<ChannelBinding>,
            label: &str,
        ) -> Result<()>;
        fn remove_decoder(instance_id: &str) -> Result<()>;
        fn remove_stacked_decoder(instance_id: &str, index: u32) -> Result<()>;
        fn update_stacked_decoder(instance_id: &str, index: u32, options: Vec<KeyValue>) -> Result<()>;
        fn set_decoder_lane_shown(instance_id: &str, lane: i32, shown: bool) -> Result<()>;
        fn set_decoder_layer_shown(instance_id: &str, layer: u32, shown: bool) -> Result<()>;
        fn set_decode_range(instance_id: &str, has_range: bool, start: u64, end: u64) -> Result<()>;
        fn set_annotation_format(instance_id: &str, format: &str) -> Result<()>;
        fn decoders() -> Vec<DecoderRaw>;
        fn annotations(
            instance_id: &str,
            row: i32,
            start: u64,
            end: u64,
            offset: u64,
            limit: u32,
            time_order: bool,
        ) -> Result<AnnotationPageRaw>;
        fn search_annotations(
            instance_id: &str,
            keyword: &str,
            row: i32,
            case_sensitive: bool,
            limit: u32,
        ) -> Result<AnnotationSearchRaw>;
        fn load_decoders(json: &str) -> Result<Vec<DecoderLoadRaw>>;

        // ---- trigger ----
        fn trigger_capabilities() -> TriggerCapsRaw;
        fn logic_trigger() -> LogicTriggerRaw;
        fn set_logic_trigger(trigger: &LogicTriggerRaw) -> Result<()>;
        fn dso_trigger() -> DsoTriggerRaw;
        fn set_dso_trigger(trigger: &DsoTriggerRaw) -> Result<()>;
        // ---- glitch filter ----
        fn glitch_state() -> GlitchStateRaw;
        fn glitch_apply(channels: &Vec<GlitchChannelRaw>) -> Result<u64>;
        fn glitch_clear() -> Result<()>;
        // ---- search ----
        fn search(from: u64, forward: bool, pattern: &str) -> Result<i64>;
        fn search_all(pattern: &str, limit: u32) -> Result<SearchRaw>;

        // ---- files ----
        fn export_formats() -> Vec<ExportFormatRaw>;
        fn import_formats() -> Vec<ImportFormatRaw>;
        /// A DSView CSV export switches to `csv` with its header's values.
        fn import_plan(path: &str, format: &str) -> Result<ImportPlanRaw>;
        /// Reads `path` with input module `format` into a new session and
        /// makes it the active one; returns its id. Nothing is created on
        /// failure (`loadFailed`, `import:<reason>`).
        fn import_file(path: &str, format: &str, values: &Vec<ExportOptionValueRaw>) -> Result<i32>;
        /// Starts saving (`save`) or exporting; the work runs on a thread
        /// of StoreSession's.
        fn store_start(save: bool, path: &str, format: &str, request: &ExportRequestRaw) -> Result<()>;
        /// Asks the running save or export to stop; it removes its file.
        fn store_cancel();
        /// The save or export stopped because of `store_cancel`.
        fn store_cancelled() -> bool;
        /// Waits for the save or export (any thread but the core's).
        fn store_wait();
        fn store_progress() -> StoreProgressRaw;
        /// Ends the save or export: its error, or `Ok`.
        fn store_finish() -> Result<()>;

        // ---- render queries (any thread) ----
        fn render_data_info() -> DataInfoRaw;
        fn render_logic_columns(channel: i32, start: f64, samples_per_column: f64, columns: u32) -> LogicColumnsRaw;
        fn render_analog_columns(channel: i32, start: f64, samples_per_column: f64, columns: u32) -> AnalogColumnsRaw;
        fn render_math_columns(start: f64, samples_per_column: f64, columns: u32) -> MathColumnsRaw;
        fn render_spectrum(columns: u32) -> SpectrumRaw;
        fn render_xy_points(max_points: u32) -> XyPointsRaw;
        fn render_decode_spans(
            instance_id: &str,
            row: i32,
            start: f64,
            samples_per_column: f64,
            columns: u32,
            max_spans: u32,
        ) -> AnnSpansRaw;
    }
}
