//! The plain data TSX sees (design §5.1): `#[derive(JsObject)]` structs and
//! `#[derive(PropEnum)]` enums, converted from the bridge's raw structs.
//!
//! Sample positions and counts cross as `number` (`f64`): exact up to 2^53
//! samples. Values TSX passes in are range-checked by [`sample_arg`].

use std::collections::BTreeMap;

use nsh_core::{JsonValue, prelude::*};
use serde::Deserialize;

use crate::{error::PxError, ffi::ffi};

/// The largest sample position a `number` holds exactly (2^53).
pub const MAX_SAMPLE: f64 = 9_007_199_254_740_992.0;

/// A sample position or count from TSX: finite, 0 ..= 2^53, rounded to the
/// nearest sample.
pub fn sample_arg(value: f64, what: &str) -> Result<u64, PxError> {
    if !value.is_finite() || value < 0.0 || value > MAX_SAMPLE {
        return Err(PxError::invalid(format!(
            "`{what}` must be a sample position from 0 to 2^53, got {value}"
        )));
    }
    Ok(value.round() as u64)
}

/// The device's work mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum WorkMode {
    /// Logic analyzer.
    #[default]
    Logic,
    /// Data acquisition (slow analog).
    Analog,
    /// Oscilloscope.
    Dso,
    /// No device, or a mode the bridge does not know.
    Unknown,
}

impl WorkMode {
    pub fn from_raw(mode: i32) -> Self {
        match mode {
            0 => WorkMode::Logic,
            1 => WorkMode::Analog,
            2 => WorkMode::Dso,
            _ => WorkMode::Unknown,
        }
    }

    pub fn raw(self) -> i32 {
        match self {
            WorkMode::Logic => 0,
            WorkMode::Analog => 1,
            WorkMode::Dso => 2,
            WorkMode::Unknown => -1,
        }
    }
}

/// A device the app can open.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct DeviceInfo {
    /// Its id, for `App.openDevice`.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Whether it is the open device.
    pub active: bool,
}

impl From<ffi::DeviceEntry> for DeviceInfo {
    fn from(d: ffi::DeviceEntry) -> Self {
        Self { id: d.id, name: d.name, active: d.active }
    }
}

/// A session of the app, shown as a tab. Only the active one streams its
/// capture; a session in the background has its `running` and `haveData`
/// refreshed on its events.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct SessionInfo {
    /// Its id, for `App.activateSession` and `App.closeSession`; never
    /// reused while the app runs.
    pub id: i32,
    /// The tab's name: the file's name (an imported file's without its
    /// extension, as PXTOOL), else the device's.
    pub title: String,
    /// `"device"` or `"file"`.
    pub kind: String,
    /// The device's name; empty before a device is open.
    pub device_name: String,
    /// The file's path; empty for a device.
    pub path: String,
    /// Whether it is the session `Session` reads and changes.
    pub active: bool,
    /// Whether a capture runs in it.
    pub running: bool,
    /// Whether it holds captured or loaded data.
    pub have_data: bool,
}

impl From<ffi::SessionRaw> for SessionInfo {
    fn from(s: ffi::SessionRaw) -> Self {
        Self {
            id: s.id,
            title: s.title,
            kind: s.kind,
            device_name: s.device_name,
            path: s.path,
            active: s.active,
            running: s.running,
            have_data: s.have_data,
        }
    }
}

/// The open device.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct CurrentDevice {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The libsigrok driver.
    pub driver: String,
    /// The file it reads, for a file; else empty.
    pub path: String,
    /// The demo device.
    pub is_demo: bool,
    /// A data file opened as a device.
    pub is_file: bool,
    /// Real hardware.
    pub is_hardware: bool,
    /// Its work mode.
    pub work_mode: WorkMode,
}

impl From<ffi::DeviceDetail> for CurrentDevice {
    fn from(d: ffi::DeviceDetail) -> Self {
        Self {
            id: d.id,
            name: d.name,
            driver: d.driver,
            path: d.path,
            is_demo: d.is_demo,
            is_file: d.is_file,
            is_hardware: d.is_hardware,
            work_mode: WorkMode::from_raw(d.work_mode),
        }
    }
}

/// Where a capture is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum CaptureState {
    /// No data yet.
    #[default]
    Empty,
    /// Starting.
    Starting,
    /// Receiving data.
    Recording,
    /// Stopping.
    Stopping,
    /// Stopped, with data.
    Stopped,
    /// Paused.
    Paused,
    /// Failed.
    Error,
}

impl CaptureState {
    pub fn from_raw(state: i32) -> Self {
        match state {
            1 => CaptureState::Starting,
            2 => CaptureState::Recording,
            3 => CaptureState::Stopping,
            4 => CaptureState::Stopped,
            5 => CaptureState::Paused,
            6 => CaptureState::Error,
            _ => CaptureState::Empty,
        }
    }

    /// Starting, recording or stopping.
    pub fn is_running(self) -> bool {
        matches!(self, CaptureState::Starting | CaptureState::Recording | CaptureState::Stopping)
    }
}

/// The capture's state and progress.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct CaptureStatus {
    /// Where the capture is.
    pub state: CaptureState,
    /// Progress from 0 to 1 (trigger wait and transfer).
    pub progress: f64,
    /// The trigger fired.
    pub triggered: bool,
    /// The capture is an instant one (a file read, an instant start).
    pub instant: bool,
    /// There is data to show.
    pub have_data: bool,
    /// A decoder is running.
    pub decoding: bool,
    /// Samples in the snapshot.
    pub samples: f64,
    /// The snapshot's sample rate in Hz.
    pub sample_rate: f64,
    /// Bytes received in the running capture.
    pub received_bytes: f64,
    /// Where the trigger of the running capture is.
    pub trigger_phase: TriggerPhase,
    /// Captures started in this session: it changes with each new one, even
    /// when a reader sees only the stopped states before and after it.
    pub captures: f64,
}

/// Where the trigger of a running capture is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum TriggerPhase {
    /// No capture runs, it runs without a trigger, or it is instant.
    #[default]
    None,
    /// The capture waits for the trigger.
    Waiting,
    /// The trigger fired; the capture records.
    Triggered,
    /// The oscilloscope runs without a trigger source (auto).
    Auto,
}

impl TriggerPhase {
    fn from_raw(phase: i32) -> Self {
        match phase {
            1 => TriggerPhase::Waiting,
            2 => TriggerPhase::Triggered,
            3 => TriggerPhase::Auto,
            _ => TriggerPhase::None,
        }
    }
}

impl From<ffi::CaptureRaw> for CaptureStatus {
    fn from(c: ffi::CaptureRaw) -> Self {
        Self {
            state: CaptureState::from_raw(c.state),
            progress: c.progress,
            triggered: c.triggered,
            instant: c.instant,
            have_data: c.have_data,
            decoding: c.decoding,
            samples: c.samples as f64,
            sample_rate: c.sample_rate as f64,
            received_bytes: c.received_bytes as f64,
            trigger_phase: TriggerPhase::from_raw(c.trigger_phase),
            captures: c.captures as f64,
        }
    }
}

/// How captures repeat.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum CollectMode {
    /// One capture.
    #[default]
    Single,
    /// Capture again after each one.
    Repeat,
    /// A rolling capture.
    Loop,
}

impl CollectMode {
    pub fn raw(self) -> i32 {
        match self {
            CollectMode::Single => 0,
            CollectMode::Repeat => 1,
            CollectMode::Loop => 2,
        }
    }
    pub fn from_raw(mode: i32) -> Self {
        match mode {
            1 => CollectMode::Repeat,
            2 => CollectMode::Loop,
            _ => CollectMode::Single,
        }
    }
}

/// The device's sampling settings and their choices.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct SampleConfig {
    /// Sample rate in Hz.
    pub sample_rate: f64,
    /// Samples per capture.
    pub sample_limit: f64,
    /// The sample rates the device offers, in Hz.
    pub sample_rates: Vec<f64>,
    /// The sample counts the device can capture, ascending.
    pub sample_depths: Vec<f64>,
    /// The most samples the hardware holds; 0 when unknown.
    pub hardware_depth: f64,
    /// The oscilloscope's time per division in ns; 0 outside DSO mode.
    pub timebase_ns: f64,
    /// The times per division the oscilloscope offers in ns, longest first;
    /// empty outside DSO mode.
    pub timebases: Vec<f64>,
    /// The work mode.
    pub work_mode: WorkMode,
    /// The work modes the device offers.
    pub work_modes: Vec<WorkMode>,
    /// How captures repeat.
    pub collect_mode: CollectMode,
    /// Seconds between captures in Repeat mode.
    pub repeat_interval: f64,
    /// The interval is fixed at 0.1 s (demo, stream mode) and not user-set.
    pub repeat_fixed: bool,
    /// The demo device's data pattern; `null` for other devices.
    pub pattern: Option<String>,
    /// The demo device's patterns.
    pub patterns: Vec<String>,
}

impl From<ffi::SampleConfigRaw> for SampleConfig {
    fn from(c: ffi::SampleConfigRaw) -> Self {
        Self {
            sample_rate: c.sample_rate as f64,
            sample_limit: c.sample_limit as f64,
            sample_rates: c.sample_rates.iter().map(|r| *r as f64).collect(),
            sample_depths: c.sample_depths.iter().map(|d| *d as f64).collect(),
            hardware_depth: c.hardware_depth as f64,
            timebase_ns: c.timebase_ns as f64,
            timebases: c.timebases.iter().map(|t| *t as f64).collect(),
            work_mode: WorkMode::from_raw(c.work_mode),
            work_modes: c.work_modes.iter().map(|m| WorkMode::from_raw(*m)).collect(),
            collect_mode: CollectMode::from_raw(c.collect_mode),
            repeat_interval: c.repeat_interval,
            repeat_fixed: c.repeat_fixed,
            pattern: (!c.pattern.is_empty()).then_some(c.pattern),
            patterns: c.patterns,
        }
    }
}

/// What a channel carries.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum TraceKind {
    /// Digital.
    #[default]
    Logic,
    /// Oscilloscope.
    Dso,
    /// Slow analog.
    Analog,
}

impl TraceKind {
    pub fn from_raw(kind: i32) -> Self {
        match kind {
            10001 => TraceKind::Dso,
            10002 => TraceKind::Analog,
            _ => TraceKind::Logic,
        }
    }
}

/// A device channel and its trace.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct TraceInfo {
    /// The channel's index.
    pub index: i32,
    /// The name shown: the typed one, else `<protocol> <channel>` of the
    /// decoder that reads it, else the driver's.
    pub name: String,
    /// The typed name, else the driver's (what a configuration file keeps).
    pub base_name: String,
    /// Whether the name was typed (or came from a file), not the driver's.
    pub custom: bool,
    /// What it carries.
    pub kind: TraceKind,
    /// Whether it is captured.
    pub enabled: bool,
    /// Its color, `#rrggbbaa` (data, not a theme token); empty before the
    /// channel has a trace.
    pub color: String,
}

impl From<ffi::TraceRaw> for TraceInfo {
    fn from(t: ffi::TraceRaw) -> Self {
        Self {
            index: t.index,
            name: t.name,
            base_name: t.base_name,
            custom: t.custom,
            kind: TraceKind::from_raw(t.kind),
            enabled: t.enabled,
            color: if t.color == 0 { String::new() } else { format!("#{:08x}", t.color) },
        }
    }
}

/// How an oscilloscope or analog input is coupled.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum Coupling {
    /// Direct: the signal as it is.
    #[default]
    Dc,
    /// Alternating: the DC part is blocked.
    Ac,
    /// The input is grounded.
    Gnd,
}

impl Coupling {
    fn from_raw(value: i32) -> Self {
        match value {
            1 => Coupling::Ac,
            2 => Coupling::Gnd,
            _ => Coupling::Dc,
        }
    }

    fn raw(self) -> i32 {
        match self {
            Coupling::Dc => 0,
            Coupling::Ac => 1,
            Coupling::Gnd => 2,
        }
    }
}

/// The vertical settings of an oscilloscope or analog channel.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ChannelConfig {
    /// The channel's index (as in `traces`).
    pub index: i32,
    /// `dso` or `analog`.
    pub kind: TraceKind,
    /// Whether it is captured; the other settings change only while it is.
    pub enabled: bool,
    /// Volts per division in mV.
    pub vdiv_mv: f64,
    /// The volts per division the device offers in mV, ascending.
    pub vdivs_mv: Vec<f64>,
    /// The zero line in the device's offset counts (the middle of the
    /// range is the middle of the screen).
    pub offset: f64,
    pub offset_min: f64,
    pub offset_max: f64,
    pub coupling: Coupling,
    /// The couplings the device offers.
    pub couplings: Vec<Coupling>,
    /// The probe attenuation (1 for a 1x probe).
    pub factor: f64,
    /// The attenuations that can be set.
    pub factors: Vec<f64>,
    /// An auto set (`dsoAutoSet`) is running on the channel.
    pub auto_set: bool,
}

impl From<ffi::ChannelConfigRaw> for ChannelConfig {
    fn from(c: ffi::ChannelConfigRaw) -> Self {
        Self {
            index: c.index,
            kind: TraceKind::from_raw(c.kind),
            enabled: c.enabled,
            vdiv_mv: c.vdiv as f64,
            vdivs_mv: c.vdivs.iter().map(|v| *v as f64).collect(),
            offset: c.offset as f64,
            offset_min: c.offset_min as f64,
            offset_max: c.offset_max as f64,
            coupling: Coupling::from_raw(c.coupling),
            couplings: c.couplings.iter().map(|m| Coupling::from_raw(*m)).collect(),
            factor: c.factor as f64,
            factors: c.factors.iter().map(|f| *f as f64).collect(),
            auto_set: c.auto_set,
        }
    }
}

/// What an oscilloscope measures of a channel on its own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum DsoMeasurementKind {
    /// Hz.
    #[default]
    Frequency,
    /// Seconds.
    Period,
    /// Percent of the period spent high.
    PositiveDuty,
    /// Percent of the period spent low.
    NegativeDuty,
    /// A count.
    PulseCount,
    /// Seconds.
    RiseTime,
    /// Seconds.
    FallTime,
    /// Seconds.
    PositiveWidth,
    /// Seconds.
    NegativeWidth,
    /// Seconds.
    BurstWidth,
    /// Volts: high level minus low level.
    Amplitude,
    /// Volts.
    HighLevel,
    /// Volts.
    LowLevel,
    /// Volts.
    Rms,
    /// Volts.
    Mean,
    /// Volts: highest minus lowest.
    PeakToPeak,
    /// Volts.
    Maximum,
    /// Volts.
    Minimum,
    /// Percent of the amplitude below the low level.
    PositiveOvershoot,
    /// Percent of the amplitude above the high level.
    NegativeOvershoot,
}

impl DsoMeasurementKind {
    /// From `DSO_MEASURE_TYPE` (`DSO_MS_FREQ` is 1).
    fn from_raw(kind: i32) -> Option<Self> {
        use DsoMeasurementKind::*;
        const ALL: [DsoMeasurementKind; 20] = [
            Frequency,
            Period,
            PositiveDuty,
            NegativeDuty,
            PulseCount,
            RiseTime,
            FallTime,
            PositiveWidth,
            NegativeWidth,
            BurstWidth,
            Amplitude,
            HighLevel,
            LowLevel,
            Rms,
            Mean,
            PeakToPeak,
            Maximum,
            Minimum,
            PositiveOvershoot,
            NegativeOvershoot,
        ];
        usize::try_from(kind - 1).ok().and_then(|i| ALL.get(i).copied())
    }
}

/// One automatic measurement of an oscilloscope channel.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct DsoMeasurement {
    /// The channel's index.
    pub channel: i32,
    pub kind: DsoMeasurementKind,
    /// In the unit of `kind`: volts, seconds, hertz, percent or a count;
    /// `null` where the scope has no value (PXTOOL shows `--`).
    pub value: Option<f64>,
}

impl DsoMeasurement {
    /// `None` for a type this version does not know.
    pub(crate) fn from_raw(m: ffi::DsoMeasurementRaw) -> Option<Self> {
        Some(Self { channel: m.channel, kind: DsoMeasurementKind::from_raw(m.kind)?, value: m.valid.then_some(m.value) })
    }
}

/// Changes to a channel's vertical settings; what is left out stays.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ChannelConfigPatch {
    /// Volts per division in mV (one of `vdivsMv`).
    pub vdiv_mv: Option<f64>,
    /// The zero line, within `offsetMin` to `offsetMax`.
    pub offset: Option<f64>,
    pub coupling: Option<Coupling>,
    /// The probe attenuation (one of `factors`).
    pub factor: Option<f64>,
}

/// A patch as the core takes it: a flag and a value per setting.
pub(crate) struct ChannelConfigArgs {
    pub vdiv: Option<u64>,
    pub offset: Option<i32>,
    pub coupling: Option<i32>,
    pub factor: Option<u64>,
}

impl ChannelConfigPatch {
    pub(crate) fn to_args(&self) -> Result<ChannelConfigArgs, PxError> {
        let whole = |value: f64, what: &str| {
            if value.is_finite() && value >= 0.0 && value.fract() == 0.0 && value <= MAX_SAMPLE {
                Ok(value as u64)
            } else {
                Err(PxError::invalid(format!("`{what}` must be a whole number, got {value}")))
            }
        };
        Ok(ChannelConfigArgs {
            vdiv: self.vdiv_mv.map(|v| whole(v, "vdivMv")).transpose()?,
            offset: self
                .offset
                .map(|v| whole(v, "offset").and_then(|n| i32::try_from(n).map_err(|_| PxError::invalid("`offset` is out of range"))))
                .transpose()?,
            coupling: self.coupling.map(Coupling::raw),
            factor: self.factor.map(|v| whole(v, "factor")).transpose()?,
        })
    }
}

/// How the math channel combines its two sources.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum MathOp {
    #[default]
    Add,
    Sub,
    Mul,
    Div,
}
impl MathOp {
    fn from_raw(value: i32) -> Self {
        match value {
            1 => MathOp::Sub,
            2 => MathOp::Mul,
            3 => MathOp::Div,
            _ => MathOp::Add,
        }
    }
    fn raw(self) -> i32 {
        match self {
            MathOp::Add => 0,
            MathOp::Sub => 1,
            MathOp::Mul => 2,
            MathOp::Div => 3,
        }
    }
}
/// The math channel: two oscilloscope channels added, subtracted, multiplied
/// or divided, drawn as its own lane in the time view.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MathState {
    /// Oscilloscope mode with two enabled channels. `setMath` rejects with
    /// `invalidState` otherwise.
    pub available: bool,
    pub enabled: bool,
    pub op: MathOp,
    /// The two source channels' indexes (as in `traces`).
    pub source1: i32,
    pub source2: i32,
    /// The channels a source can be: the enabled oscilloscope channels.
    pub sources: Vec<i32>,
    /// Per division in thousandths of `unit` (500 is 500 mV for a sum).
    pub vdiv: f64,
    /// The divisions that can be set, ascending.
    pub vdivs: Vec<f64>,
    /// The result's unit: `V`, `V*V` or `V/V`.
    pub unit: String,
    /// The zero line's height in the lane, 0 (bottom) to 1 (top).
    pub zero: f64,
}
impl From<ffi::MathStateRaw> for MathState {
    fn from(m: ffi::MathStateRaw) -> Self {
        Self {
            available: m.available,
            enabled: m.enabled,
            op: MathOp::from_raw(m.op),
            source1: m.source1,
            source2: m.source2,
            sources: m.sources,
            vdiv: m.vdiv as f64,
            vdivs: m.vdivs.iter().map(|v| *v as f64).collect(),
            unit: m.unit,
            zero: m.zero,
        }
    }
}
/// The window the FFT applies to the samples.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum FftWindow {
    #[default]
    Rectangle,
    Hann,
    Hamming,
    Blackman,
    FlatTop,
}
impl FftWindow {
    fn from_raw(value: i32) -> Self {
        match value {
            1 => FftWindow::Hann,
            2 => FftWindow::Hamming,
            3 => FftWindow::Blackman,
            4 => FftWindow::FlatTop,
            _ => FftWindow::Rectangle,
        }
    }
    fn raw(self) -> i32 {
        match self {
            FftWindow::Rectangle => 0,
            FftWindow::Hann => 1,
            FftWindow::Hamming => 2,
            FftWindow::Blackman => 3,
            FftWindow::FlatTop => 4,
        }
    }
}
/// The spectrum's vertical axis.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum FftYMode {
    /// Volts (RMS), 0 to full scale.
    #[default]
    Linear,
    /// dBV (RMS) over `dbvRange` below full scale.
    Dbv,
}
impl FftYMode {
    fn from_raw(value: i32) -> Self {
        if value == 1 { FftYMode::Dbv } else { FftYMode::Linear }
    }
    fn raw(self) -> i32 {
        match self {
            FftYMode::Linear => 0,
            FftYMode::Dbv => 1,
        }
    }
}
/// The FFT spectrum of one oscilloscope channel, drawn by the waveform view
/// with `view: "spectrum"`.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct FftState {
    /// Oscilloscope mode with an enabled channel. `setFft` rejects with
    /// `invalidState` otherwise.
    pub available: bool,
    pub enabled: bool,
    /// The channel the options belong to: the enabled one, else the first
    /// enabled channel. One source runs at a time.
    pub source: i32,
    /// The channels a source can be: the enabled oscilloscope channels.
    pub sources: Vec<i32>,
    /// Samples per transform, one of `lengths`.
    pub length: f64,
    pub lengths: Vec<f64>,
    /// Every n-th sample is used, one of `intervals` (they depend on `length`).
    pub interval: f64,
    pub intervals: Vec<f64>,
    pub window: FftWindow,
    /// Leave the DC bin out of the picture.
    pub dc_ignored: bool,
    pub y_mode: FftYMode,
    /// Decibels shown below full scale in `Dbv` mode, one of `dbvRanges`.
    pub dbv_range: f64,
    pub dbv_ranges: Vec<f64>,
    /// The visible fraction of the spectrum, 0 to 1 (1: all of it).
    pub scale: f64,
    /// The visible part's left edge, 0 to `1 - scale`.
    pub offset: f64,
    /// Frequency step of one bin in Hz.
    pub bin_hz: f64,
    /// The highest frequency in Hz (the right edge at `scale` 1).
    pub nyquist_hz: f64,
}
impl From<ffi::FftStateRaw> for FftState {
    fn from(f: ffi::FftStateRaw) -> Self {
        Self {
            available: f.available,
            enabled: f.enabled,
            source: f.source,
            sources: f.sources,
            length: f.length as f64,
            lengths: f.lengths.iter().map(|v| *v as f64).collect(),
            interval: f64::from(f.interval),
            intervals: f.intervals.iter().map(|v| f64::from(*v)).collect(),
            window: FftWindow::from_raw(f.window),
            dc_ignored: f.dc_ignored,
            y_mode: FftYMode::from_raw(f.y_mode),
            dbv_range: f64::from(f.dbv_range),
            dbv_ranges: f.dbv_ranges.iter().map(|v| f64::from(*v)).collect(),
            scale: f.scale,
            offset: f.offset,
            bin_hz: f.bin_hz,
            nyquist_hz: f.nyquist_hz,
        }
    }
}
/// The Lissajous (XY) plot of two oscilloscope channels, drawn by the
/// waveform view with `view: "xy"`.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct XyState {
    /// Oscilloscope mode with two enabled channels. `setXy` rejects with
    /// `invalidState` otherwise.
    pub available: bool,
    pub enabled: bool,
    /// The channel on the horizontal axis (an index of `sources`).
    pub x: i32,
    /// The channel on the vertical axis.
    pub y: i32,
    /// The channels an axis can be: the enabled oscilloscope channels.
    pub sources: Vec<i32>,
    /// Share of the capture plotted, `percentMin` to 100.
    pub percent: f64,
    pub percent_min: f64,
}
impl From<ffi::XyStateRaw> for XyState {
    fn from(x: ffi::XyStateRaw) -> Self {
        Self {
            available: x.available,
            enabled: x.enabled,
            x: x.x,
            y: x.y,
            sources: x.sources,
            percent: f64::from(x.percent),
            percent_min: f64::from(x.percent_min),
        }
    }
}
/// Math, FFT and the XY plot: the oscilloscope's functions.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct FunctionState {
    pub math: MathState,
    pub fft: FftState,
    pub xy: XyState,
}
impl From<ffi::FunctionStateRaw> for FunctionState {
    fn from(f: ffi::FunctionStateRaw) -> Self {
        Self { math: f.math.into(), fft: f.fft.into(), xy: f.xy.into() }
    }
}
/// Changes to the math channel; what is left out stays. Changing `op` or the
/// sources resets the volts per division and the zero line.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MathPatch {
    pub enabled: Option<bool>,
    pub op: Option<MathOp>,
    /// Both sources, or none: `[source1, source2]` (indexes of `sources`).
    pub sources: Option<Vec<i32>>,
    /// One of `vdivs`.
    pub vdiv: Option<f64>,
    /// 0 to 1.
    pub zero: Option<f64>,
}
/// A patch as the core takes it: a flag and a value per setting.
pub(crate) struct MathArgs {
    pub enabled: Option<bool>,
    pub op: Option<i32>,
    pub sources: Option<(i32, i32)>,
    pub vdiv: Option<u64>,
    pub zero: Option<f64>,
}
impl MathPatch {
    pub(crate) fn to_args(&self) -> Result<MathArgs, PxError> {
        let sources = match &self.sources {
            None => None,
            Some(list) if list.len() == 2 => Some((list[0], list[1])),
            Some(list) => {
                return Err(PxError::invalid(format!("`sources` takes two channels, got {}", list.len())));
            }
        };
        let vdiv = match self.vdiv {
            None => None,
            Some(v) if v.is_finite() && v >= 0.0 && v.fract() == 0.0 && v <= MAX_SAMPLE => Some(v as u64),
            Some(v) => return Err(PxError::invalid(format!("`vdiv` must be a whole number, got {v}"))),
        };
        if let Some(z) = self.zero
            && !(0.0..=1.0).contains(&z)
        {
            return Err(PxError::invalid(format!("`zero` must be from 0 to 1, got {z}")));
        }
        Ok(MathArgs { enabled: self.enabled, op: self.op.map(MathOp::raw), sources, vdiv, zero: self.zero })
    }
}
/// Changes to the FFT; what is left out stays. Every value is checked against
/// the lists in `FftState` before one is applied.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct FftPatch {
    pub enabled: Option<bool>,
    /// An enabled channel; the FFT moves to it (and turns the others off).
    pub source: Option<i32>,
    /// One of `lengths`.
    pub length: Option<f64>,
    /// One of `intervals` for the (new) length.
    pub interval: Option<f64>,
    pub window: Option<FftWindow>,
    pub dc_ignored: Option<bool>,
    pub y_mode: Option<FftYMode>,
    /// One of `dbvRanges`.
    pub dbv_range: Option<f64>,
}
/// A patch as the core takes it: a flag and a value per setting.
pub(crate) struct FftArgs {
    pub enabled: Option<bool>,
    pub source: Option<i32>,
    pub length: Option<u64>,
    pub interval: Option<i32>,
    pub window: Option<i32>,
    pub dc_ignored: Option<bool>,
    pub y_mode: Option<i32>,
    pub dbv_range: Option<i32>,
}
/// A whole number from 0 up to `max`, or an `InvalidRequest` naming `what`.
fn whole(what: &str, value: Option<f64>, max: f64) -> Result<Option<f64>, PxError> {
    match value {
        None => Ok(None),
        Some(v) if v.is_finite() && v >= 0.0 && v.fract() == 0.0 && v <= max => Ok(Some(v)),
        Some(v) => Err(PxError::invalid(format!("`{what}` must be a whole number, got {v}"))),
    }
}
impl FftPatch {
    pub(crate) fn to_args(&self) -> Result<FftArgs, PxError> {
        Ok(FftArgs {
            enabled: self.enabled,
            source: self.source,
            length: whole("length", self.length, MAX_SAMPLE)?.map(|v| v as u64),
            interval: whole("interval", self.interval, f64::from(i32::MAX))?.map(|v| v as i32),
            window: self.window.map(FftWindow::raw),
            dc_ignored: self.dc_ignored,
            y_mode: self.y_mode.map(FftYMode::raw),
            dbv_range: whole("dbvRange", self.dbv_range, f64::from(i32::MAX))?.map(|v| v as i32),
        })
    }
}
/// Changes to the XY plot; what is left out stays. Every value is checked
/// before one is applied.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct XyPatch {
    pub enabled: Option<bool>,
    /// An enabled oscilloscope channel.
    pub x: Option<i32>,
    /// An enabled oscilloscope channel.
    pub y: Option<i32>,
    /// A whole number from `percentMin` to 100.
    pub percent: Option<f64>,
}
/// A patch as the core takes it: a flag and a value per setting.
pub(crate) struct XyArgs {
    pub enabled: Option<bool>,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub percent: Option<i32>,
}
impl XyPatch {
    pub(crate) fn to_args(&self) -> Result<XyArgs, PxError> {
        Ok(XyArgs {
            enabled: self.enabled,
            x: self.x,
            y: self.y,
            percent: whole("percent", self.percent, 100.0)?.map(|v| v as i32),
        })
    }
}
/// Changes to a trace; what is left out stays.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct TracePatch {
    /// A new name.
    pub name: Option<String>,
    /// Captured or not.
    pub enabled: Option<bool>,
    /// A new color, `#rrggbb` or `#rrggbbaa`.
    pub color: Option<String>,
}

/// `#rrggbb` or `#rrggbbaa` as 0xRRGGBBAA.
pub fn parse_color(text: &str) -> Result<u32, PxError> {
    let hex = text.strip_prefix('#').unwrap_or(text);
    let value = u32::from_str_radix(hex, 16)
        .map_err(|_| PxError::invalid(format!("not a color: {text}")))?;
    match hex.len() {
        6 => Ok((value << 8) | 0xff),
        8 => Ok(value),
        _ => Err(PxError::invalid(format!("not a color: {text}"))),
    }
}

/// A time cursor.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Cursor {
    /// Its key, stable while it exists.
    pub key: f64,
    /// Its sample position.
    pub sample: f64,
}

/// A Y cursor: a voltage level on an analog or oscilloscope channel.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct YCursor {
    /// Its key, stable while it exists (apart from the time cursors' keys).
    pub key: f64,
    /// The channel's index.
    pub channel: i32,
    /// The level in volts.
    pub volts: f64,
}

/// Where pulse measurements are taken.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct MeasurePoint {
    /// The channel's index.
    pub channel: i32,
    /// The sample position.
    pub sample: f64,
}

/// The viewport, cursors and measure point.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ViewState {
    /// The waveform's width in pixels, as last reported.
    pub width: f64,
    /// Seconds per pixel.
    pub scale: f64,
    /// The left edge in pixels.
    pub offset: f64,
    /// Samples per pixel.
    pub samples_per_pixel: f64,
    /// The sample at the left edge.
    pub offset_samples: f64,
    /// The largest scale (the whole capture in the width).
    pub max_scale: f64,
    /// The trigger's sample, when there is one.
    pub trigger_sample: Option<f64>,
    /// The time cursors.
    pub cursors: Vec<Cursor>,
    /// The Y (voltage) cursors, in the order they were added; cleared by a
    /// device, mode or capture change.
    pub y_cursors: Vec<YCursor>,
    /// Where pulses are measured, when set.
    pub measure_point: Option<MeasurePoint>,
}

impl From<ffi::ViewRaw> for ViewState {
    fn from(v: ffi::ViewRaw) -> Self {
        Self {
            width: v.width as f64,
            scale: v.scale,
            offset: v.offset as f64,
            samples_per_pixel: v.samples_per_pixel,
            offset_samples: v.offset_samples,
            max_scale: v.max_scale,
            trigger_sample: (v.trig_index > 0).then_some(v.trig_index as f64),
            cursors: v
                .cursors
                .iter()
                .map(|c| Cursor { key: c.key as f64, sample: c.sample as f64 })
                .collect(),
            y_cursors: crate::ycursor::list()
                .into_iter()
                .map(|c| YCursor { key: c.key as f64, channel: c.channel, volts: c.volts })
                .collect(),
            measure_point: v.measure_valid.then_some(MeasurePoint {
                channel: v.measure_channel,
                sample: v.measure_sample as f64,
            }),
        }
    }
}

/// What a measurement is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum MeasurementKind {
    /// The pulse's width (s).
    #[default]
    Width,
    /// The period (s).
    Period,
    /// The frequency (Hz).
    Frequency,
    /// The duty cycle (%).
    Duty,
    /// A kind the bridge does not know.
    Other,
}

/// A measured value in base units.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Measurement {
    /// What it is.
    pub kind: MeasurementKind,
    /// The value in `unit`.
    pub value: f64,
    /// `"s"`, `"Hz"` or `"%"`.
    pub unit: String,
    /// Whether the value could be measured.
    pub valid: bool,
}

impl From<ffi::MeasurementRaw> for Measurement {
    fn from(m: ffi::MeasurementRaw) -> Self {
        Self {
            kind: match m.kind {
                0 => MeasurementKind::Width,
                1 => MeasurementKind::Period,
                2 => MeasurementKind::Frequency,
                3 => MeasurementKind::Duty,
                _ => MeasurementKind::Other,
            },
            value: m.value,
            unit: m.unit,
            valid: m.valid,
        }
    }
}

/// The edges of a logic channel between two samples.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct EdgeCount {
    /// Whether the channel has data for the whole range; the counts are 0 when not.
    pub valid: bool,
    pub rising: f64,
    pub falling: f64,
    /// `rising + falling`.
    pub total: f64,
}
impl From<ffi::EdgeCountRaw> for EdgeCount {
    fn from(e: ffi::EdgeCountRaw) -> Self {
        Self { valid: e.valid, rising: e.rising as f64, falling: e.falling as f64, total: (e.rising + e.falling) as f64 }
    }
}
/// The pulse of a logic channel around a sample: PXTOOL's hover measure
/// (width, period, frequency, duty) with the edges it spans.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Pulse {
    /// False off the data, on a channel without an edge, or while the core is busy.
    pub valid: bool,
    /// Whether a second edge closes the period (period, frequency, duty).
    pub period_valid: bool,
    /// The edge before the sample, the next edge and the one after it (samples; `end` 0 without a period).
    pub start: f64,
    pub mid: f64,
    pub end: f64,
    /// Seconds, seconds, Hz, percent.
    pub width: f64,
    pub period: f64,
    pub frequency: f64,
    pub duty: f64,
}
impl From<ffi::PulseRaw> for Pulse {
    fn from(p: ffi::PulseRaw) -> Self {
        Self {
            valid: p.valid,
            period_valid: p.period_valid,
            start: p.start as f64,
            mid: p.mid as f64,
            end: p.end as f64,
            width: p.width,
            period: p.period,
            frequency: p.frequency,
            duty: p.duty,
        }
    }
}
/// The core's log: what it records and where the file is.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct LogOptions {
    /// What the core logs, 0 to 5: none, error, warning, info, debug, detail.
    pub level: i32,
    /// Whether the log is written to the file at `path`.
    pub save_to_file: bool,
    /// This start's log file (`logs/<start time>.jsonl`); empty when none could be created.
    pub path: String,
    /// Whether the file exists now.
    pub file_exists: bool,
    /// The file's size in bytes; 0 when it does not exist.
    pub file_size: f64,
}

impl LogOptions {
    /// The settings and the file's state, read now.
    pub fn read() -> Self {
        let o = crate::log::options();
        let meta = std::fs::metadata(&o.path).ok().filter(|m| m.is_file());
        Self {
            level: o.level,
            save_to_file: o.save_to_file,
            path: o.path.to_string_lossy().into_owned(),
            file_exists: meta.is_some(),
            file_size: meta.map_or(0, |m| m.len()) as f64,
        }
    }
}

/// The log settings `App.setLogOptions` takes.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct LogSettings {
    /// What the core logs, 0 to 5: none, error, warning, info, debug, detail.
    pub level: i32,
    /// Write the log to the file.
    pub save_to_file: bool,
}

/// The display options the core acts on (PXTOOL's Display options).
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct DisplayOptions {
    /// While logic data streams in (loop and stream captures), the view follows the newest data.
    pub auto_scroll: bool,
    /// The view centres on the trigger position when the trigger arrives.
    pub trig_pos_middle: bool,
    /// An aborted repeat capture's data replaces the last complete one.
    pub used_abort_data: bool,
}

impl From<ffi::DisplayOptionsRaw> for DisplayOptions {
    fn from(d: ffi::DisplayOptionsRaw) -> Self {
        Self { auto_scroll: d.auto_scroll, trig_pos_middle: d.trig_pos_middle, used_abort_data: d.used_abort_data }
    }
}

/// A decoder's input channel.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct DecoderChannel {
    /// Its id, the key of `DecoderSpec.channels`.
    pub id: String,
    /// Its name.
    pub name: String,
    /// A description.
    pub desc: String,
    /// Whether the decoder runs without it.
    pub optional: bool,
}

/// One of a decoder's options.
#[derive(Debug, Clone, Default, PartialEq, JsObject, Deserialize)]
pub struct DecoderOption {
    /// Its id, the key of `DecoderSpec.options`.
    pub id: String,
    /// A description.
    #[serde(default)]
    pub desc: String,
    /// `"enum"`, `"int"`, `"double"`, `"string"` or `"bool"`.
    #[serde(rename = "type", default)]
    pub kind: String,
    /// Its default value, when it has one.
    #[serde(default)]
    pub default: Option<JsonValue>,
    /// The values an `"enum"` option takes.
    #[serde(default)]
    pub values: Vec<JsonValue>,
}

/// A decoder the app can add.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct DecoderInfo {
    /// Its id (`"uart_c"`).
    pub id: String,
    /// Its short name.
    pub name: String,
    /// Its long name.
    pub long_name: String,
    /// Its input channels.
    pub channels: Vec<DecoderChannel>,
    /// Its options.
    pub options: Vec<DecoderOption>,
    /// What it reads: `"logic"` for the captured channels, or the name of
    /// the output of a decoder it can be stacked on.
    pub inputs: Vec<String>,
    /// What a decoder stacked on it can read.
    pub outputs: Vec<String>,
}

impl From<ffi::DecoderDescRaw> for DecoderInfo {
    fn from(d: ffi::DecoderDescRaw) -> Self {
        #[derive(Deserialize)]
        struct Options {
            #[serde(default)]
            options: Vec<DecoderOption>,
        }
        let options = serde_json::from_str::<Options>(&d.options_json)
            .map(|o| o.options)
            .unwrap_or_default();
        Self {
            id: d.id,
            name: d.name,
            long_name: d.long_name,
            channels: d
                .channels
                .into_iter()
                .map(|c| DecoderChannel { id: c.id, name: c.name, desc: c.desc, optional: c.optional })
                .collect(),
            options,
            inputs: d.inputs,
            outputs: d.outputs,
        }
    }
}

/// A decoder to add.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct DecoderSpec {
    /// The decoder's id (`"uart_c"`).
    pub id: String,
    /// Channel id to channel index (`{ rxtx: 5 }`).
    pub channels: BTreeMap<String, i32>,
    /// Option id to value (`{ baudrate: 115200 }`); left out, the
    /// decoder's defaults.
    pub options: Option<BTreeMap<String, JsonValue>>,
    /// The name shown for it; left out, the decoder's name.
    pub label: Option<String>,
    /// The instance id of a decoder to stack this one on: it reads that
    /// decoder's output (`DecoderInfo.inputs` / `outputs`) instead of the
    /// channels, which are ignored. `add_decoder` then returns that
    /// instance id.
    pub stack_on: Option<String>,
}

impl DecoderSpec {
    /// The options as the core takes them: strings.
    pub fn option_pairs(&self) -> Vec<ffi::KeyValue> {
        self.options
            .iter()
            .flatten()
            .map(|(key, value)| ffi::KeyValue {
                key: key.clone(),
                value: match value {
                    JsonValue::String(s) => s.clone(),
                    JsonValue::Bool(true) => "True".into(),
                    JsonValue::Bool(false) => "False".into(),
                    other => other.to_string(),
                },
            })
            .collect()
    }

    pub fn channel_bindings(&self) -> Vec<ffi::ChannelBinding> {
        self.channels
            .iter()
            .map(|(channel, index)| ffi::ChannelBinding { channel: channel.clone(), index: *index })
            .collect()
    }
}

/// A row of a decoder's annotations.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct DecoderRow {
    /// Its index, for `AnnotationQuery.row`.
    pub index: i32,
    /// Its title.
    pub title: String,
    /// How many annotations it has.
    pub count: f64,
}

/// A decoder stacked on another.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct StackedDecoder {
    /// The decoder's id.
    pub decoder_id: String,
    /// Its name.
    pub name: String,
    /// The option values it runs with.
    pub options: BTreeMap<String, JsonValue>,
    /// Its rows are drawn on the waveform.
    pub shown: bool,
}

/// A decoder's row on the waveform.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct DecoderLane {
    /// Its index, for `Session.setDecoderLaneShown` and the waveform.
    pub index: i32,
    /// The layer it belongs to: 0 is the decoder, 1.. its stacked decoders.
    pub layer: i32,
    /// Its title.
    pub title: String,
    /// The row's own show flag (PXTOOL's gshow), set with
    /// `Session.setDecoderLaneShown`. Whether its layer is shown and whether
    /// it has annotations are applied separately when it is drawn.
    pub shown: bool,
    /// How many annotations it has.
    pub count: f64,
}

/// The samples a decoder decodes, when not the whole capture.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct DecodeRange {
    /// The first sample.
    pub start: f64,
    /// The last sample.
    pub end: f64,
}

/// A decoder of the session and its progress.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct DecoderState {
    /// Its instance id.
    pub instance_id: String,
    /// The decoder's id.
    pub decoder_id: String,
    /// Its name.
    pub name: String,
    /// Whether it is decoding.
    pub running: bool,
    /// Progress from 0 to 1.
    pub progress: f64,
    /// Why it failed, when it did: the decoder's own message.
    pub error: Option<String>,
    /// The decode ran out of memory (PXTOOL's "Out of Memory"); the app
    /// words it, `error` does not say it.
    pub out_of_memory: bool,
    /// A required channel is unassigned, so it does not decode.
    pub missing_channels: bool,
    /// The channels it runs with: channel id to channel index (the shape of
    /// `DecoderSpec.channels`). Unassigned channels are left out.
    pub channels: BTreeMap<String, i32>,
    /// The option values it runs with (the shape of `DecoderSpec.options`):
    /// numbers, booleans and strings, enum values as `DecoderOption.values`
    /// lists them.
    pub options: BTreeMap<String, JsonValue>,
    /// Its annotation rows.
    pub rows: Vec<DecoderRow>,
    /// The decoders stacked on it, bottom first.
    pub stack: Vec<StackedDecoder>,
    /// The decoder's own rows are drawn on the waveform.
    pub shown: bool,
    /// Its rows on the waveform (PXTOOL's trace rows): every layer's, shown
    /// or not, layer by layer. `rows` stays the protocol list's.
    pub lanes: Vec<DecoderLane>,
    /// The samples it decodes; `null` for the whole capture.
    pub range: Option<DecodeRange>,
    /// How numbers read in its annotations: `"hex"`, `"dec"`, `"oct"`,
    /// `"bin"` or `"ascii"`.
    pub format: String,
    /// Whether `format` changes any of its annotations: it has numeric
    /// annotations whose text takes the number. False while it decodes.
    pub numeric: bool,
}

impl From<ffi::DecoderRaw> for DecoderState {
    fn from(d: ffi::DecoderRaw) -> Self {
        Self {
            instance_id: d.instance_id,
            decoder_id: d.decoder_id,
            name: d.name,
            running: d.running,
            progress: d.progress as f64 / 100.0,
            error: (!d.error.is_empty()).then_some(d.error),
            out_of_memory: d.out_of_memory,
            missing_channels: d.missing_channels,
            channels: d.channels.into_iter().map(|b| (b.channel, b.index)).collect(),
            options: serde_json::from_str(&d.options_json).unwrap_or_default(),
            rows: d
                .rows
                .into_iter()
                .map(|r| DecoderRow { index: r.index, title: r.title, count: r.count as f64 })
                .collect(),
            stack: d
                .stack
                .into_iter()
                .map(|s| StackedDecoder {
                    decoder_id: s.decoder_id,
                    name: s.name,
                    options: serde_json::from_str(&s.options_json).unwrap_or_default(),
                    shown: s.shown,
                })
                .collect(),
            shown: d.shown,
            lanes: d
                .lanes
                .into_iter()
                .map(|l| DecoderLane {
                    index: l.index,
                    layer: l.layer,
                    title: l.title,
                    shown: l.shown,
                    count: l.count as f64,
                })
                .collect(),
            range: d.has_range.then(|| DecodeRange { start: d.range_start as f64, end: d.range_end as f64 }),
            format: d.format,
            numeric: d.numeric,
        }
    }
}

/// A page of a decoder's annotations.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct AnnotationQuery {
    /// The decoder's instance id.
    pub instance_id: String,
    /// One row; left out, every row (row by row).
    pub row: Option<i32>,
    /// The first sample of the range; left out, 0.
    pub start: Option<f64>,
    /// The last sample of the range; left out, the end.
    pub end: Option<f64>,
    /// How many matching annotations to skip.
    pub offset: Option<f64>,
    /// How many to return (1 to 10000; left out, 1000).
    pub limit: Option<u32>,
    /// `"row"` (left out): row by row. `"time"`: the rows merged by start
    /// sample.
    pub order: Option<String>,
}

/// A keyword to find in a decoder's annotations.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct AnnotationSearchQuery {
    /// The decoder's instance id.
    pub instance_id: String,
    /// The text to find in any of an annotation's texts.
    pub keyword: String,
    /// One row; left out, every row.
    pub row: Option<i32>,
    /// Whether upper and lower case differ (left out, no).
    pub case_sensitive: Option<bool>,
    /// At most how many matches to return (1 to 100000; left out, 10000).
    pub limit: Option<u32>,
}

/// The annotations that match a keyword.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct AnnotationSearchResult {
    /// How many are in `items`.
    pub count: f64,
    /// The matches, in time order.
    pub items: Vec<Annotation>,
    /// Where each match is in the list `annotations` gives for the same
    /// scope: with `row`, its place in that row (row order); without, its
    /// place among all rows with `order: "time"`.
    pub positions: Vec<f64>,
    /// There are more matches than `limit`.
    pub truncated: bool,
}

/// A decoded annotation.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Annotation {
    /// Its row.
    pub row: i32,
    /// Its first sample.
    pub start: f64,
    /// Its last sample.
    pub end: f64,
    /// The decoder's annotation class.
    pub ann_class: i32,
    /// Its texts, longest first.
    pub texts: Vec<String>,
}

/// Annotations matching a query.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct AnnotationPage {
    /// How many annotations match in all.
    pub total: f64,
    /// This page of them.
    pub items: Vec<Annotation>,
}

impl From<ffi::AnnotationPageRaw> for AnnotationPage {
    fn from(p: ffi::AnnotationPageRaw) -> Self {
        Self {
            total: p.total as f64,
            items: p
                .items
                .into_iter()
                .map(|a| Annotation {
                    row: a.row,
                    start: a.start as f64,
                    end: a.end as f64,
                    ann_class: a.ann_class,
                    texts: a.texts,
                })
                .collect(),
        }
    }
}

impl From<ffi::AnnotationSearchRaw> for AnnotationSearchResult {
    fn from(r: ffi::AnnotationSearchRaw) -> Self {
        Self {
            count: r.count as f64,
            truncated: r.truncated,
            positions: r.positions.into_iter().map(|p| p as f64).collect(),
            items: r
                .items
                .into_iter()
                .map(|a| Annotation {
                    row: a.row,
                    start: a.start as f64,
                    end: a.end as f64,
                    ann_class: a.ann_class,
                    texts: a.texts,
                })
                .collect(),
        }
    }
}

/// How one saved decoder was restored.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct DecoderLoadResult {
    /// The id in the file (`"0:uart"`).
    pub saved_id: String,
    /// The decoder used (`"uart_c"`).
    pub resolved_id: String,
    /// The restored decoder's instance id; `null` when it was skipped.
    pub instance_id: Option<String>,
    /// A required channel is unassigned.
    pub missing_channels: bool,
    /// Why it was skipped.
    pub error: Option<String>,
}

impl From<ffi::DecoderLoadRaw> for DecoderLoadResult {
    fn from(r: ffi::DecoderLoadRaw) -> Self {
        Self {
            saved_id: r.saved_id,
            resolved_id: r.resolved_id,
            instance_id: (!r.instance_id.is_empty()).then_some(r.instance_id),
            missing_channels: r.missing_channels,
            error: (!r.error.is_empty()).then_some(r.error),
        }
    }
}

/// A part of a session configuration file that was not applied.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ConfigSkip {
    /// The section: `deviceOptions`, `channels`, `trigger`, `collectMode`.
    pub section: String,
    /// Why it was left out.
    pub reason: String,
}

/// What loading a session configuration (`.dsc`) did.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ConfigLoadResult {
    /// The sections applied: `collectMode`, `deviceOptions`, `channels`,
    /// `trigger`, `decoders`.
    pub applied: Vec<String>,
    /// What was left out and why.
    pub skipped: Vec<ConfigSkip>,
    /// How each saved decoder was restored.
    pub decoders: Vec<DecoderLoadResult>,
}

impl From<ffi::ConfigLoadRaw> for ConfigLoadResult {
    fn from(r: ffi::ConfigLoadRaw) -> Self {
        Self {
            applied: r.applied,
            skipped: r.skipped.into_iter().map(|s| ConfigSkip { section: s.section, reason: s.reason }).collect(),
            decoders: r.decoders.into_iter().map(Into::into).collect(),
        }
    }
}

/// How an export option is edited.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum ExportOptionKind {
    /// On or off.
    #[default]
    Bool,
    /// One of `choices`.
    Choice,
    /// A number.
    Number,
    /// Text.
    Text,
}

/// An option of an export format (`sr_option`): the format's own settings,
/// such as the width of an ASCII export. Only the default of its `kind` is set.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ExportOption {
    /// What `ExportOptionValue.id` names.
    pub id: String,
    /// The module's name for it.
    pub name: String,
    /// A sentence about it.
    pub description: String,
    pub kind: ExportOptionKind,
    pub bool_default: Option<bool>,
    pub number_default: Option<f64>,
    /// The default text, or the default choice.
    pub text_default: Option<String>,
    /// The values a choice takes.
    pub choices: Vec<String>,
}

impl From<ffi::ExportOptionRaw> for ExportOption {
    fn from(o: ffi::ExportOptionRaw) -> Self {
        let kind = match o.kind {
            0 => ExportOptionKind::Bool,
            1 => ExportOptionKind::Choice,
            2 => ExportOptionKind::Number,
            _ => ExportOptionKind::Text,
        };
        Self {
            id: o.id,
            name: o.name,
            description: o.description,
            kind,
            bool_default: (kind == ExportOptionKind::Bool).then_some(o.bool_default),
            number_default: (kind == ExportOptionKind::Number).then_some(o.number_default),
            text_default: matches!(kind, ExportOptionKind::Choice | ExportOptionKind::Text).then_some(o.text_default),
            choices: o.choice_ids,
        }
    }
}

/// The value of one export option: exactly one field, the one of its kind
/// (a choice is `textValue`).
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ExportOptionValue {
    /// The option's `id`.
    pub id: String,
    pub bool_value: Option<bool>,
    pub number_value: Option<f64>,
    pub text_value: Option<String>,
}

impl ExportOptionValue {
    pub(crate) fn to_raw(&self) -> Result<ffi::ExportOptionValueRaw, PxError> {
        let set = [self.bool_value.is_some(), self.number_value.is_some(), self.text_value.is_some()];
        if set.iter().filter(|s| **s).count() != 1 {
            return Err(PxError::invalid("an export option value has exactly one of boolValue, numberValue and textValue"));
        }
        Ok(ffi::ExportOptionValueRaw {
            id: self.id.clone(),
            kind: if self.bool_value.is_some() { 0 } else if self.number_value.is_some() { 2 } else { 3 },
            bool_value: self.bool_value.unwrap_or(false),
            number_value: self.number_value.unwrap_or(0.0),
            text_value: self.text_value.clone().unwrap_or_default(),
        })
    }
}

impl From<ffi::ExportOptionValueRaw> for ExportOptionValue {
    fn from(v: ffi::ExportOptionValueRaw) -> Self {
        Self {
            id: v.id,
            bool_value: (v.kind == 0).then_some(v.bool_value),
            number_value: (v.kind == 2).then_some(v.number_value),
            text_value: (v.kind == 3).then_some(v.text_value),
        }
    }
}
/// A format files are imported from (a libsigrok input module), in
/// PXTOOL's order.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ImportFormat {
    /// Its id (`"csv"`), for `App.importPlan` and `App.importFile`.
    pub id: String,
    /// The module's description.
    pub description: String,
    /// Its file extensions; empty when it takes any file.
    pub extensions: Vec<String>,
    /// Its options, edited as in PXTOOL: listed values are a choice (a
    /// numeric one as decimal text), a 64-bit integer is decimal `text`.
    /// Empty when it has none.
    pub options: Vec<ExportOption>,
}
impl From<ffi::ImportFormatRaw> for ImportFormat {
    fn from(f: ffi::ImportFormatRaw) -> Self {
        Self {
            id: f.id,
            description: f.description,
            extensions: f.extensions,
            options: f.options.into_iter().map(Into::into).collect(),
        }
    }
}
/// How a file is to be imported: the format, switched to `"csv"` for a CSV
/// that DSView exported, and the option values that go with it.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ImportPlan {
    /// The format to import with.
    pub format_id: String,
    /// Values preset over the format's defaults (DSView CSV: its sample
    /// rate and channels); empty otherwise.
    pub options: Vec<ExportOptionValue>,
}
impl From<ffi::ImportPlanRaw> for ImportPlan {
    fn from(p: ffi::ImportPlanRaw) -> Self {
        Self { format_id: p.format_id, options: p.options.into_iter().map(Into::into).collect() }
    }
}
/// The file type of a protocol list export; both are written alike.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum ProtocolExportFormat {
    /// Comma-separated values (`.csv`).
    #[default]
    Csv,
    /// Text (`.txt`), the same lines.
    Txt,
}

/// A protocol list export: a decoder's annotations to a file.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ProtocolExportOptions {
    /// The file to write.
    pub path: String,
    /// The decoder's instance id.
    pub instance_id: String,
    /// Its rows to write (`DecoderRow.index`), a column each; left out,
    /// every row with annotations.
    pub rows: Option<Vec<i32>>,
    /// Left out, CSV.
    pub format: Option<ProtocolExportFormat>,
}

/// A format the session exports to.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ExportFormat {
    /// Its id (`"csv"`), for `ExportOptions.format`.
    pub id: String,
    /// A description.
    pub description: String,
    /// Its file extensions.
    pub extensions: Vec<String>,
    /// It takes logic data.
    pub logic: bool,
    /// It takes analog data.
    pub analog: bool,
    /// The format's own options (`ExportOptions.options`); empty for most.
    pub options: Vec<ExportOption>,
}
impl From<ffi::ExportFormatRaw> for ExportFormat {
    fn from(f: ffi::ExportFormatRaw) -> Self {
        Self {
            id: f.id,
            description: f.description,
            extensions: f.extensions,
            logic: f.logic,
            analog: f.analog,
            options: f.options.into_iter().map(Into::into).collect(),
        }
    }
}

/// An export.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ExportOptions {
    /// The file to write.
    pub path: String,
    /// The format's id; left out, from the path's extension.
    pub format: Option<String>,
    /// Logic data only: export from this sample (a cursor). The two ends are
    /// put in order; either may be left out (from the start, to the end).
    /// Equal ends are `invalidRequest` ("Data range error"), as is a range
    /// wholly past the data.
    pub start_sample: Option<f64>,
    /// See `startSample`.
    pub end_sample: Option<f64>,
    /// Logic data only: the channels to export (left out: all enabled
    /// ones); each needs captured data.
    pub channels: Option<Vec<i32>>,
    /// Logic data only: `true` writes every sample, `false` only the rows
    /// where the data changes (PXTOOL's original / compressed). Left out:
    /// the app's saved setting.
    pub original: Option<bool>,
    /// Values for the format's own options (`ExportFormat.options`).
    pub options: Option<Vec<ExportOptionValue>>,
}

impl ExportOptions {
    pub(crate) fn request(&self) -> Result<ffi::ExportRequestRaw, PxError> {
        let end = |v: Option<f64>| match v {
            None => Ok(-1.0),
            Some(v) if v.is_finite() && v >= 0.0 => Ok(v),
            Some(_) => Err(PxError::invalid("a range end is a sample number, 0 or more")),
        };
        let (start, stop) = (end(self.start_sample)?, end(self.end_sample)?);
        let options = match &self.options {
            Some(list) => list.iter().map(ExportOptionValue::to_raw).collect::<Result<Vec<_>, _>>()?,
            None => Vec::new(),
        };
        Ok(ffi::ExportRequestRaw {
            has_range: start >= 0.0 || stop >= 0.0,
            start,
            end: stop,
            has_channels: self.channels.is_some(),
            channels: self.channels.clone().unwrap_or_default(),
            has_original: self.original.is_some(),
            original: self.original.unwrap_or(false),
            options,
        })
    }
}

/// How serious a message is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum MessageLevel {
    /// For information.
    #[default]
    Info,
    /// Something went partly wrong.
    Warning,
    /// Something failed.
    Error,
}

/// A message from the core for the user (it used to be a modal box); the
/// UI decides how to show it.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Message {
    /// Increasing per message.
    pub id: f64,
    /// How serious it is.
    pub level: MessageLevel,
    /// The text (English, from the core).
    pub text: String,
}

/// One field of a log line, as text.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct LogField {
    pub key: String,
    /// The value as JSON text without quotes around a string.
    pub value: String,
}

/// A record of the core's log, the same the log file gets.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct LogLine {
    /// Increasing per record; never reused while the app runs.
    pub id: f64,
    /// Milliseconds since the Unix epoch.
    pub ts_ms: f64,
    /// `error`, `warning`, `info`, `debug` or `detail`.
    pub level: String,
    /// `core`, `sr`, `decoder`, `ui`, `mcp` or `app`.
    pub source: String,
    /// The part of a core message before its first colon; empty when none.
    pub module: String,
    /// The session the record belongs to; -1 when none.
    pub session: i32,
    pub msg: String,
    /// The extra fields, in the order they were logged.
    pub fields: Vec<LogField>,
}

impl LogLine {
    pub fn from_record(id: u64, r: crate::log::LogRecord) -> Self {
        use serde_json::Value;
        Self {
            id: id as f64,
            ts_ms: r.ts_ms as f64,
            level: r.level.as_str().to_string(),
            source: r.source,
            module: r.module.unwrap_or_default(),
            session: r.session.and_then(|s| i32::try_from(s).ok()).unwrap_or(-1),
            msg: r.msg,
            fields: r
                .fields
                .into_iter()
                .map(|(key, value)| LogField {
                    key,
                    value: match value {
                        Value::String(s) => s,
                        other => other.to_string(),
                    },
                })
                .collect(),
        }
    }
}

/// A file type the open dialog offers.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct PathFilter {
    /// Its name ("PXStudio data").
    pub name: String,
    /// The extensions it matches, without the dot.
    pub extensions: Vec<String>,
}
/// How `App.pickOpenPath` shows the native open dialog.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct PickOpenPathOptions {
    /// The dialog's title (none: the system's).
    pub title: Option<String>,
    /// The label of the confirming button (none: the system's).
    pub button_label: Option<String>,
    /// The absolute folder the dialog starts in (none: the system's choice).
    pub directory: Option<String>,
    /// The file types offered (none: any).
    pub filters: Option<Vec<PathFilter>>,
}
/// The native dialog for `options`: one file, no folders.
pub fn open_dialog_from(options: &PickOpenPathOptions) -> nsh_core::file_dialog::OpenDialog {
    use nsh_core::file_dialog::{FileFilter, OpenDialog};
    let mut dialog = OpenDialog::files().multiple(false);
    if let Some(title) = options.title.as_deref().filter(|t| !t.is_empty()) {
        dialog = dialog.title(title);
    }
    if let Some(label) = options.button_label.as_deref().filter(|t| !t.is_empty()) {
        dialog = dialog.button_label(label);
    }
    if let Some(dir) = options.directory.as_deref().filter(|t| !t.is_empty()) {
        dialog = dialog.directory(dir);
    }
    for f in options.filters.iter().flatten() {
        dialog = dialog.filter(FileFilter::new(f.name.clone(), f.extensions.clone()));
    }
    dialog
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn open_dialog_follows_the_options() {
        let d = open_dialog_from(&PickOpenPathOptions {
            title: Some("Open File".into()),
            button_label: Some("Open".into()),
            directory: Some("/tmp".into()),
            filters: Some(vec![PathFilter { name: "PXStudio data".into(), extensions: vec!["dsl".into()] }]),
        });
        assert_eq!(d.title.as_deref(), Some("Open File"));
        assert_eq!(d.button_label.as_deref(), Some("Open"));
        assert_eq!(d.directory.as_deref(), Some(std::path::Path::new("/tmp")));
        assert_eq!(d.filters.len(), 1);
        assert_eq!(d.filters[0].name, "PXStudio data");
        assert!(d.picks_files() && !d.picks_folders());
        let bare = open_dialog_from(&PickOpenPathOptions::default());
        assert!(bare.title.is_none() && bare.directory.is_none() && bare.filters.is_empty());
    }
    #[test]
    fn holdoff_is_in_device_units_of_10_ns() {
        assert_eq!(holdoff_ns_to_raw(1.0e6), 100_000); // 1 ms
        assert_eq!(holdoff_ns_to_raw(1.0e9), 100_000_000); // 1 s
        assert_eq!(holdoff_ns_to_raw(HOLDOFF_MAX_NS), 1_000_000_000);
        assert_eq!(holdoff_raw_to_ns(100_000), 1.0e6);
        assert_eq!(holdoff_raw_to_ns(holdoff_ns_to_raw(2.5e7)), 2.5e7);
        let t = DsoTrigger::from(DsoTrigger { holdoff_ns: 1.0e6, ..DsoTrigger::default() }.to_raw().unwrap());
        assert_eq!(t.holdoff_ns, 1.0e6);
    }


    #[test]
    fn samples_are_range_checked() {
        assert_eq!(sample_arg(0.0, "s").unwrap(), 0);
        assert_eq!(sample_arg(1234.4, "s").unwrap(), 1234);
        assert_eq!(sample_arg(MAX_SAMPLE, "s").unwrap(), 1 << 53);
        assert!(sample_arg(-1.0, "s").is_err());
        assert!(sample_arg(f64::NAN, "s").is_err());
        assert!(sample_arg(f64::INFINITY, "s").is_err());
        assert!(sample_arg(MAX_SAMPLE * 2.0, "s").is_err());
    }

    #[test]
    fn colors_parse() {
        assert_eq!(parse_color("#ff8000").unwrap(), 0xff8000ff);
        assert_eq!(parse_color("#11223344").unwrap(), 0x11223344);
        assert!(parse_color("#123").is_err());
        assert!(parse_color("red").is_err());
    }

    #[test]
    fn decoder_options_become_strings() {
        let spec = DecoderSpec {
            id: "uart_c".into(),
            channels: BTreeMap::from([("rxtx".into(), 5)]),
            options: Some(BTreeMap::from([
                ("baudrate".into(), JsonValue::from(115200)),
                ("format".into(), JsonValue::from("hex")),
                ("invert".into(), JsonValue::from(false)),
            ])),
            label: None,
            stack_on: None,
        };
        let pairs: Vec<_> = spec.option_pairs().into_iter().map(|kv| (kv.key, kv.value)).collect();
        assert_eq!(
            pairs,
            [
                ("baudrate".to_string(), "115200".to_string()),
                ("format".into(), "hex".into()),
                ("invert".into(), "False".into())
            ]
        );
    }
}

/// A wheel event over the waveform, in the waveform's points.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsObject)]
pub struct WheelInput {
    /// The pointer's x.
    pub x: f64,
    /// As the DOM's: positive `dy` scrolls down, positive `dx` right.
    pub dx: f64,
    pub dy: f64,
    /// `deltaMode` is `"lines"` (a mouse wheel).
    pub lines: bool,
    /// Ctrl or ⌘ held: fine zoom.
    pub fine: bool,
    /// Shift held: pan.
    pub pan: bool,
}

/// An analog or oscilloscope lane as the pointer sees it, in the waveform's
/// points from its top (the lanes TSX draws, scrolled): where the lane is and
/// what its top and bottom mean in volts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize, JsObject)]
pub struct YLane {
    /// The channel's index.
    pub channel: i32,
    /// The lane's top edge, and its height.
    pub top: f64,
    pub height: f64,
    /// The volts at the lane's bottom and top (its value axis).
    pub min: f64,
    pub max: f64,
}

/// What a drag on the waveform moves.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct DragInfo {
    /// The cursor's key, or `null` when the drag pans (or moves a Y cursor).
    pub cursor: Option<f64>,
    /// The Y cursor's key when the drag moves one, else `null`.
    pub y_cursor: Option<f64>,
}

/// What is under a point of the waveform.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct HitInfo {
    /// The sample there.
    pub sample: f64,
    /// The cursor there (within 5 points), or `null`.
    pub cursor: Option<f64>,
    /// The Y cursor within 5 points of the pointer's y, or `null`.
    pub y_cursor: Option<f64>,
    /// The analog or oscilloscope lane's channel under the pointer's y, or `null`.
    pub channel: Option<i32>,
    /// The volts at the pointer's y in that lane, or `null`.
    pub volts: Option<f64>,
}

// ---- trigger ----

/// How a logic trigger is set up.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum TriggerMode {
    /// One condition per channel.
    #[default]
    Simple,
    /// Stages, each matching two patterns.
    Advanced,
    /// Start, stop and clock flags, then the data bits.
    Serial,
}

impl TriggerMode {
    fn from_raw(mode: i32) -> Self {
        match mode {
            1 => TriggerMode::Advanced,
            2 => TriggerMode::Serial,
            _ => TriggerMode::Simple,
        }
    }

    fn raw(self) -> i32 {
        match self {
            TriggerMode::Simple => 0,
            TriggerMode::Advanced => 1,
            TriggerMode::Serial => 2,
        }
    }
}

/// How a stage combines its two patterns.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum TriggerLogic {
    /// Either pattern matches.
    Or,
    /// Both patterns match.
    #[default]
    And,
}

/// One stage of an advanced trigger. A pattern has one symbol per channel,
/// channel 0 first: `0` low, `1` high, `X` any, `R` rising, `F` falling,
/// `C` either edge.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct TriggerStage {
    /// The first pattern.
    pub value0: String,
    /// The second pattern.
    pub value1: String,
    /// The first pattern must not match.
    pub inv0: bool,
    /// The second pattern must not match.
    pub inv1: bool,
    /// How the two combine.
    pub logic: TriggerLogic,
    /// The matches must follow each other directly.
    pub contiguous: bool,
    /// How many times the first pattern matches before the stage passes
    /// (1 or more).
    pub count: u32,
}

/// The serial trigger: it waits for the start flag, then clocks in the data
/// bits on the data channel at each clock flag, up to the stop flag.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct SerialTrigger {
    /// Pattern of the start flag.
    pub start: String,
    /// Pattern of the stop flag.
    pub stop: String,
    /// Pattern of the clock flag.
    pub clock: String,
    /// The data channel's index.
    pub data_channel: i32,
    /// The data value to match, a pattern.
    pub data: String,
    /// Data bits, 1 to 16.
    pub bits: u32,
}

/// The logic analyzer's trigger.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct LogicTrigger {
    /// A capture waits for the trigger. A simple trigger with no condition
    /// is no trigger.
    pub enabled: bool,
    /// Percent of the capture before the trigger (1 to
    /// `TriggerCapabilities.maxPosition`).
    pub position: u32,
    pub mode: TriggerMode,
    /// The simple trigger's pattern, one symbol per channel.
    pub simple: String,
    /// The advanced trigger's stages (1 to `maxStages`).
    pub stages: Vec<TriggerStage>,
    pub serial: SerialTrigger,
}

impl From<ffi::LogicTriggerRaw> for LogicTrigger {
    fn from(t: ffi::LogicTriggerRaw) -> Self {
        Self {
            enabled: t.enabled,
            position: t.position,
            mode: TriggerMode::from_raw(t.mode),
            simple: t.simple,
            stages: t
                .stages
                .into_iter()
                .map(|s| TriggerStage {
                    value0: s.value0,
                    value1: s.value1,
                    inv0: s.inv0,
                    inv1: s.inv1,
                    logic: if s.logic == 0 { TriggerLogic::Or } else { TriggerLogic::And },
                    contiguous: s.contiguous,
                    count: s.count,
                })
                .collect(),
            serial: SerialTrigger {
                start: t.serial_start,
                stop: t.serial_stop,
                clock: t.serial_clock,
                data_channel: t.serial_channel,
                data: t.serial_data,
                bits: t.serial_bits,
            },
        }
    }
}

impl From<&LogicTrigger> for ffi::LogicTriggerRaw {
    fn from(t: &LogicTrigger) -> Self {
        Self {
            enabled: t.enabled,
            position: t.position,
            mode: t.mode.raw(),
            simple: t.simple.clone(),
            stages: t
                .stages
                .iter()
                .map(|s| ffi::TriggerStageRaw {
                    value0: s.value0.clone(),
                    value1: s.value1.clone(),
                    inv0: s.inv0,
                    inv1: s.inv1,
                    logic: if s.logic == TriggerLogic::Or { 0 } else { 1 },
                    contiguous: s.contiguous,
                    count: s.count,
                })
                .collect(),
            serial_start: t.serial.start.clone(),
            serial_stop: t.serial.stop.clone(),
            serial_clock: t.serial.clock.clone(),
            serial_channel: t.serial.data_channel,
            serial_data: t.serial.data.clone(),
            serial_bits: t.serial.bits,
        }
    }
}

/// What a DSO trigger watches.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum DsoTriggerSource {
    /// No trigger: the capture runs on its own.
    #[default]
    Auto,
    /// Channel 0.
    Ch0,
    /// Channel 1.
    Ch1,
    /// Channel 0 and channel 1.
    Ch0AndCh1,
    /// Channel 0 or channel 1.
    Ch0OrCh1,
}

impl DsoTriggerSource {
    fn from_raw(source: i32) -> Self {
        match source {
            1 => DsoTriggerSource::Ch0,
            2 => DsoTriggerSource::Ch1,
            3 => DsoTriggerSource::Ch0AndCh1,
            4 => DsoTriggerSource::Ch0OrCh1,
            _ => DsoTriggerSource::Auto,
        }
    }

    fn raw(self) -> i32 {
        match self {
            DsoTriggerSource::Auto => 0,
            DsoTriggerSource::Ch0 => 1,
            DsoTriggerSource::Ch1 => 2,
            DsoTriggerSource::Ch0AndCh1 => 3,
            DsoTriggerSource::Ch0OrCh1 => 4,
        }
    }
}

/// The edge a DSO trigger fires on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum DsoTriggerSlope {
    #[default]
    Rising,
    Falling,
}

/// The oscilloscope's trigger.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct DsoTrigger {
    /// Percent of the capture before the trigger (1 to 99).
    pub position: u32,
    pub source: DsoTriggerSource,
    pub slope: DsoTriggerSlope,
    /// The channel the edge is on, when the source is a single channel.
    pub channel: u32,
    /// Noise sensitivity, 0 to 15.
    pub margin: u32,
    /// Hold off time in nanoseconds (0 to 10 s).
    pub holdoff_ns: f64,
    /// The trigger level in mV at the probe input of `channel` (0 is the
    /// channel's zero volts). Setting it changes the level of `channel`
    /// when it differs from the one read last, so sending back what was read
    /// leaves it. It stays within `levelMin` to `levelMax`.
    pub level: f64,
    /// The lowest level `channel` can be set to now (read only).
    pub level_min: f64,
    /// The highest level (read only).
    pub level_max: f64,
}

/// The device counts hold off in units of 10 ns (PXTOOL sends `slider * unitNs / 10`
/// and reads back `raw * 10`); the API speaks nanoseconds.
pub(crate) const HOLDOFF_UNIT_NS: f64 = 10.0;
/// The longest hold off, in nanoseconds (raw 1e9).
pub(crate) const HOLDOFF_MAX_NS: f64 = 10.0e9;

pub(crate) fn holdoff_ns_to_raw(ns: f64) -> u64 {
    (ns / HOLDOFF_UNIT_NS).round() as u64
}

pub(crate) fn holdoff_raw_to_ns(raw: u64) -> f64 {
    raw as f64 * HOLDOFF_UNIT_NS
}

impl From<ffi::DsoTriggerRaw> for DsoTrigger {
    fn from(t: ffi::DsoTriggerRaw) -> Self {
        Self {
            position: t.position.max(0) as u32,
            source: DsoTriggerSource::from_raw(t.source),
            slope: if t.slope == 1 { DsoTriggerSlope::Falling } else { DsoTriggerSlope::Rising },
            channel: t.channel.max(0) as u32,
            margin: t.margin.max(0) as u32,
            holdoff_ns: holdoff_raw_to_ns(t.holdoff),
            level: t.level,
            level_min: t.level_min,
            level_max: t.level_max,
        }
    }
}

impl DsoTrigger {
    pub fn to_raw(&self) -> Result<ffi::DsoTriggerRaw, PxError> {
        let in_range = |value: u32, max: u32, what: &str| {
            if value > max {
                Err(PxError::invalid(format!("`{what}` must be at most {max}, got {value}")))
            } else {
                Ok(value as i32)
            }
        };
        if !self.holdoff_ns.is_finite() || self.holdoff_ns < 0.0 || self.holdoff_ns > HOLDOFF_MAX_NS {
            return Err(PxError::invalid("`holdoffNs` must be from 0 to 10000000000"));
        }
        if !self.level.is_finite() {
            return Err(PxError::invalid("`level` must be a number"));
        }
        Ok(ffi::DsoTriggerRaw {
            position: in_range(self.position, 99, "position")?,
            source: self.source.raw(),
            slope: if self.slope == DsoTriggerSlope::Falling { 1 } else { 0 },
            channel: in_range(self.channel, 1, "channel")?,
            margin: in_range(self.margin, 15, "margin")?,
            holdoff: holdoff_ns_to_raw(self.holdoff_ns),
            level: self.level,
            level_min: self.level_min,
            level_max: self.level_max,
        })
    }
}

/// What the open device's trigger can do.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct TriggerCapabilities {
    /// A device is open.
    pub present: bool,
    /// The trigger can be changed (a file has none).
    pub editable: bool,
    /// The device is in logic mode: `TriggerState.logic` applies.
    pub logic: bool,
    /// The device is in oscilloscope mode: `TriggerState.dso` applies.
    pub dso: bool,
    /// Advanced and serial triggers work (not in stream mode).
    pub advanced: bool,
    /// The device streams (a trigger position of 1 only).
    pub stream: bool,
    /// Logic channels a pattern has symbols for.
    pub channels: u32,
    /// Most advanced stages.
    pub max_stages: u32,
    pub min_position: u32,
    pub max_position: u32,
    /// The DSO trigger settings the device can change: `position`,
    /// `source`, `slope`, `channel`, `holdoff`, `margin`.
    pub dso_fields: Vec<String>,
}

impl From<ffi::TriggerCapsRaw> for TriggerCapabilities {
    fn from(c: ffi::TriggerCapsRaw) -> Self {
        Self {
            present: c.present,
            editable: c.editable,
            logic: c.logic,
            dso: c.dso,
            advanced: c.advanced,
            stream: c.stream,
            channels: c.channels,
            max_stages: c.max_stages,
            min_position: c.min_position,
            max_position: c.max_position,
            dso_fields: c.dso_fields,
        }
    }
}

/// What a search for a pattern found.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct SearchResult {
    /// The matching samples, in order.
    pub hits: Vec<f64>,
    /// There are more matches than the limit; `hits` holds the first ones.
    pub truncated: bool,
}

impl From<ffi::SearchRaw> for SearchResult {
    fn from(r: ffi::SearchRaw) -> Self {
        Self { hits: r.hits.into_iter().map(|h| h as f64).collect(), truncated: r.truncated }
    }
}

/// The trigger settings and what the device allows.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct TriggerState {
    pub capabilities: TriggerCapabilities,
    pub logic: LogicTrigger,
    pub dso: DsoTrigger,
}

/// Which pulses a glitch filter removes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum GlitchMode {
    /// Short runs of either level.
    #[default]
    Both,
    /// Short high runs (spikes on a low line).
    High,
    /// Short low runs (dips on a high line).
    Low,
}

impl GlitchMode {
    pub fn raw(self) -> i32 {
        match self {
            GlitchMode::Both => 0,
            GlitchMode::High => 1,
            GlitchMode::Low => 2,
        }
    }
    pub fn from_raw(mode: i32) -> Self {
        match mode {
            1 => GlitchMode::High,
            2 => GlitchMode::Low,
            _ => GlitchMode::Both,
        }
    }
}

/// One logic channel's post-processing: polarity and glitch removal.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct GlitchChannel {
    /// The channel's index.
    pub index: i32,
    /// Flip the channel's level.
    pub invert: bool,
    /// Remove glitches no longer than `threshold`.
    pub enabled: bool,
    /// The longest glitch in samples (1 to 9999).
    pub threshold: u32,
    pub mode: GlitchMode,
}

impl From<ffi::GlitchChannelRaw> for GlitchChannel {
    fn from(c: ffi::GlitchChannelRaw) -> Self {
        Self { index: c.index, invert: c.invert, enabled: c.enabled, threshold: c.threshold, mode: GlitchMode::from_raw(c.mode) }
    }
}

impl From<&GlitchChannel> for ffi::GlitchChannelRaw {
    fn from(c: &GlitchChannel) -> Self {
        Self { index: c.index, invert: c.invert, enabled: c.enabled, threshold: c.threshold, mode: c.mode.raw() }
    }
}

/// Why the glitch filter cannot run now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum GlitchBlock {
    /// It can run.
    #[default]
    None,
    /// There is no logic data.
    NoData,
    /// A capture is running.
    Capturing,
    /// The data is a loop capture.
    Loop,
    /// The device is not in logic analyzer mode.
    NotLogic,
}

/// The glitch filter and signal invert: the last settings, whether they are
/// in the data now, and whether they can run.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct GlitchFilterState {
    /// The settings of every logic channel (the last applied, or the defaults).
    pub channels: Vec<GlitchChannel>,
    /// The filter is in the data.
    pub applied: bool,
    /// Regions the filter flipped, when applied.
    pub regions: f64,
    pub block: GlitchBlock,
}

impl From<ffi::GlitchStateRaw> for GlitchFilterState {
    fn from(s: ffi::GlitchStateRaw) -> Self {
        Self {
            channels: s.channels.into_iter().map(Into::into).collect(),
            applied: s.applied,
            regions: s.regions as f64,
            block: match s.block {
                1 => GlitchBlock::NoData,
                2 => GlitchBlock::Capturing,
                3 => GlitchBlock::Loop,
                4 => GlitchBlock::NotLogic,
                _ => GlitchBlock::None,
            },
        }
    }
}

/// How a device option is edited.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum DeviceOptionKind {
    /// On or off (`boolValue`).
    #[default]
    Bool,
    /// One of `choices` (`choiceValue`).
    Choice,
    /// A number within `min` to `max` (`numberValue`).
    Number,
}

/// One entry of a choice option.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct DeviceOptionChoice {
    /// What `setDeviceOption` takes.
    pub id: String,
    /// What to show.
    pub label: String,
}

/// A setting the device's driver lists (`SR_CONF_DEVICE_OPTIONS`). Only the
/// value field of its `kind` is set.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct DeviceOption {
    /// A stable name, e.g. `vth` or `clock_edge`.
    pub id: String,
    /// The driver's `SR_CONF_*` key.
    pub key: i32,
    /// The driver's name for the option.
    pub label: String,
    pub kind: DeviceOptionKind,
    pub bool_value: Option<bool>,
    pub number_value: Option<f64>,
    /// The id of the current choice.
    pub choice_value: Option<String>,
    pub choices: Vec<DeviceOptionChoice>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    /// Digits after the point to show a number with.
    pub decimals: i32,
    /// The number's unit; empty for none.
    pub unit: String,
    /// The option cannot change (a file's options).
    pub locked: bool,
}

impl From<ffi::DeviceOptionRaw> for DeviceOption {
    fn from(o: ffi::DeviceOptionRaw) -> Self {
        let kind = match o.kind {
            0 => DeviceOptionKind::Bool,
            1 => DeviceOptionKind::Choice,
            _ => DeviceOptionKind::Number,
        };
        let choices = o
            .choice_ids
            .into_iter()
            .zip(o.choice_labels)
            .map(|(id, label)| DeviceOptionChoice { id, label })
            .collect();
        Self {
            id: o.id,
            key: o.key,
            label: o.label,
            kind,
            bool_value: (kind == DeviceOptionKind::Bool).then_some(o.bool_value),
            number_value: (kind == DeviceOptionKind::Number).then_some(o.number_value),
            choice_value: (kind == DeviceOptionKind::Choice).then_some(o.choice_value),
            choices,
            min: (o.has_range).then_some(o.min),
            max: (o.has_range).then_some(o.max),
            step: (o.has_range).then_some(o.step),
            decimals: o.decimals,
            unit: o.unit,
            locked: o.locked,
        }
    }
}

/// The value `setDeviceOption` takes: exactly one field, the one of the
/// option's `kind`.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct DeviceOptionValue {
    pub bool_value: Option<bool>,
    pub number_value: Option<f64>,
    pub choice_value: Option<String>,
}
