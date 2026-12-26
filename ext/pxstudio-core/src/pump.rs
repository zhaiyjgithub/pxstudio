//! The event pump (design §4.1): core events → NSH signals.
//!
//! Core callbacks only push [`CoreEvent`]s into a channel
//! ([`crate::core::subscribe`]). One task per NSH surface, started on the
//! first export call, takes them on the engine thread, folds a batch into a
//! [`Dirty`] set, reads only the dirty state from the core thread in one
//! call, and writes the surface's signals (`global::<T>()`), each only when
//! its value changed. High-frequency events (data updated, received length)
//! hold the batch open for one display frame, so a running capture updates
//! the signals at about 60 Hz.

use std::time::Duration;

use futures_util::StreamExt;
use nsh_core::prelude::*;

use crate::{
    core::{self, CoreEvent, EventKind},
    error::PxError,
    ffi::ffi,
    model::*,
};

/// How long a batch with high-frequency events stays open (~60 Hz).
const FRAME: Duration = Duration::from_millis(16);
/// How often the pump looks for new log records.
const LOG_POLL: Duration = Duration::from_millis(200);
/// Lines kept in `App.logLines()`.
const LOG_LINES: usize = 2000;
/// Messages kept in `App.messages()`.
const MESSAGE_LOG: usize = 100;

// Interface messages (pv/interface/icallbacks.h).
const MSG_DURATION_UPDATED: i64 = 6004; // DSV_MSG_DEVICE_DURATION_UPDATED
const MSG_CAPTURE_FIRST: i64 = 5001; // DSV_MSG_START_COLLECT_WORK_PREV
const MSG_CAPTURE_LAST: i64 = 5007; // DSV_MSG_REV_END_PACKET
const MSG_CLEAR_DECODE_DATA: i64 = 8001;
const MSG_TRIG_NEXT_COLLECT: i64 = 7001;

/// What a batch of events made stale.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Dirty {
    pub capture: bool,
    pub config: bool,
    pub traces: bool,
    pub view: bool,
    pub decoders: bool,
    pub device: bool,
    pub devices: bool,
    pub trigger: bool,
    pub glitch: bool,
    pub options: bool,
    /// The oscilloscope and analog channels' vertical settings.
    pub probes: bool,
    /// The oscilloscope's automatic measurements.
    pub measures: bool,
    /// Math, FFT and the XY plot.
    pub functions: bool,
    /// The list of sessions (tabs).
    pub sessions: bool,
    /// The batch has high-frequency events: hold it open for a frame.
    pub high_rate: bool,
}

impl Dirty {
    /// Everything (the first read, and after a call that changes much).
    pub fn all() -> Self {
        Self {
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
        }
    }

    pub fn any(&self) -> bool {
        self.sessions || self.capture || self.config || self.traces || self.view || self.decoders || self.device || self.devices || self.trigger || self.glitch || self.options || self.probes || self.measures || self.functions
    }

    /// Folds `event` in.
    pub fn add(&mut self, event: &CoreEvent) {
        match event.kind {
            EventKind::CoreMessage => {
                self.capture = true;
                match event.code {
                    MSG_CAPTURE_FIRST..=MSG_CAPTURE_LAST | MSG_TRIG_NEXT_COLLECT => {
                        self.view = true;
                        self.decoders = true;
                    }
                    MSG_CLEAR_DECODE_DATA => self.decoders = true,
                    // A new time per division: the sample rate and the view change.
                    MSG_DURATION_UPDATED => {
                        self.config = true;
                        self.view = true;
                    }
                    // Device list, options, mode, current device, data pool.
                    _ => {
                        self.config = true;
                        self.traces = true;
                        self.view = true;
                        self.decoders = true;
                        self.device = true;
                        self.devices = true;
                        self.trigger = true;
                        self.glitch = true;
                        self.options = true;
                        self.probes = true;
                        self.measures = true;
                        self.functions = true;
                    }
                }
            }
            EventKind::DataUpdated | EventKind::ReceivedLength => {
                self.capture = true;
                self.glitch = true;
                self.decoders = true;
                self.measures = true;
                self.high_rate = true;
            }
            EventKind::TriggerReceived
            | EventKind::FrameBegan
            | EventKind::FrameEnded
            | EventKind::RepeatHold => {
                self.capture = true;
                self.view = true;
                self.glitch = true;
                // Auto set moves the volts per division and the trigger level between frames.
                if event.kind == EventKind::FrameEnded {
                    self.probes = true;
                    self.trigger = true;
                    self.measures = true;
                }
            }
            EventKind::SignalsChanged => {
                self.traces = true;
                self.glitch = true;
                self.config = true;
                self.trigger = true;
                self.options = true;
                self.probes = true;
                self.measures = true;
                self.functions = true;
            }
            EventKind::SessionError => self.capture = true,
            EventKind::DecodeDone => {
                self.decoders = true;
                self.capture = true;
            }
            EventKind::ViewChanged => self.view = true,
            EventKind::TriggerChanged => self.trigger = true,
            EventKind::ProbesChanged => self.probes = true,
            EventKind::FunctionsChanged => self.functions = true,
            // Another session is the active one: everything the accessors
            // read comes from it.
            EventKind::SessionsChanged => *self = Self { high_rate: self.high_rate, ..Self::all() },
            _ => {}
        }
        // The tabs show whether a capture runs and whether there is data.
        if self.capture {
            self.sessions = true;
        }
    }
}

/// The surface's pump has started (`global`: one per surface).
#[derive(Clone, Default)]
struct PumpStarted(bool);

/// The message log's next id.
#[derive(Clone, Default)]
struct NextMessageId(u64);

/// Starts this surface's pump once. Call where Rust's reactive runtime
/// runs (a function with `cx`, an `async` export).
pub fn ensure() {
    let started = global::<PumpStarted>();
    if started.with_untracked(|s| s.0) {
        return;
    }
    started.update(|s| s.0 = true);
    crate::mcp::autostart();
    // Under no owner: the task lives as long as the surface.
    Owner::detached().run(|| {
        spawn(run());
        spawn(run_log());
    });
}
/// Copies the core's log records into `App.logLines()`: the first pass takes
/// the whole in-memory ring (this start's records), then one batch every
/// [`LOG_POLL`] when something was logged (one atomic load when not).
async fn run_log() {
    let mut seen = 0;
    loop {
        if crate::log::last_seq() != seen {
            let batch = crate::log::since(seen);
            if let Some((last, _)) = batch.last() {
                seen = *last;
            }
            global::<Vec<LogLine>>().update(|lines| fold_log(lines, batch));
        }
        timer(LOG_POLL).await;
    }
}
/// Appends `batch` to `lines`, keeping the newest [`LOG_LINES`].
fn fold_log(lines: &mut Vec<LogLine>, batch: Vec<(u64, crate::log::LogRecord)>) {
    lines.extend(batch.into_iter().map(|(id, record)| LogLine::from_record(id, record)));
    let extra = lines.len().saturating_sub(LOG_LINES);
    lines.drain(..extra);
}

async fn run() {
    let mut events = core::subscribe();
    if let Err(e) = refresh(Dirty::all()).await {
        log_message(MessageLevel::Error, format!("The core did not start: {}", e.message));
        return;
    }
    while let Some(first) = events.next().await {
        let mut dirty = Dirty::default();
        take(&first, &mut dirty);
        while let Ok(event) = events.try_recv() {
            take(&event, &mut dirty);
        }
        if dirty.high_rate {
            timer(FRAME).await;
            while let Ok(event) = events.try_recv() {
                take(&event, &mut dirty);
            }
        }
        if dirty.any() {
            let _ = refresh(dirty).await;
        }
    }
}

fn take(event: &CoreEvent, dirty: &mut Dirty) {
    if event.kind == EventKind::Message {
        let level = match event.code {
            2 => MessageLevel::Error,
            1 => MessageLevel::Warning,
            _ => MessageLevel::Info,
        };
        log_message(level, event.text.clone());
    } else {
        dirty.add(event);
    }
}

fn log_message(level: MessageLevel, text: String) {
    // The log file gets it too (and the Log panel shows it from there).
    notice(level, &text);
    let next = global::<NextMessageId>();
    let id = next.with_untracked(|n| n.0) + 1;
    next.update(|n| n.0 = id);
    global::<Vec<Message>>().update(|log| {
        log.push(Message { id: id as f64, level, text });
        let extra = log.len().saturating_sub(MESSAGE_LOG);
        log.drain(..extra);
    });
}

/// Records a message in the log, as `app`/`message`.
fn notice(level: MessageLevel, text: &str) {
    crate::log::notice(
        match level {
            MessageLevel::Error => crate::log::Level::Error,
            MessageLevel::Warning => crate::log::Level::Warning,
            MessageLevel::Info => crate::log::Level::Info,
        },
        text,
    );
}
/// The state a [`Dirty`] set asks for, read in one core call.
#[derive(Clone, Default)]
struct Snapshot {
    capture: Option<CaptureStatus>,
    config: Option<SampleConfig>,
    traces: Option<Vec<TraceInfo>>,
    view: Option<ViewState>,
    decoders: Option<Vec<DecoderState>>,
    device: Option<Option<CurrentDevice>>,
    devices: Option<Vec<DeviceInfo>>,
    trigger: Option<TriggerState>,
    glitch: Option<GlitchFilterState>,
    options: Option<Vec<DeviceOption>>,
    probes: Option<Vec<ChannelConfig>>,
    measures: Option<Vec<DsoMeasurement>>,
    functions: Option<FunctionState>,
    sessions: Option<Vec<SessionInfo>>,
}

/// Reads what `dirty` names from the core and writes the changed signals.
pub async fn refresh(dirty: Dirty) -> Result<(), PxError> {
    let snapshot = core::call(move || {
        let d = dirty;
        Snapshot {
            capture: d.capture.then(|| ffi::capture_status().into()),
            config: d.config.then(|| ffi::sample_config().into()),
            traces: (d.traces || d.decoders).then(|| ffi::traces().into_iter().map(Into::into).collect()),
            view: d.view.then(|| ffi::view_state().into()),
            decoders: d.decoders.then(|| ffi::decoders().into_iter().map(Into::into).collect()),
            device: d.device.then(|| {
                let device = ffi::current_device();
                (!device.id.is_empty()).then(|| device.into())
            }),
            devices: d.devices.then(|| ffi::device_list().into_iter().map(Into::into).collect()),
            trigger: d.trigger.then(crate::api::read_trigger_state),
            glitch: d.glitch.then(crate::api::read_glitch_state),
            options: d.options.then(|| ffi::list_device_options().into_iter().map(Into::into).collect()),
            probes: d.probes.then(|| ffi::channel_configs().into_iter().map(Into::into).collect()),
            measures: d.measures.then(crate::api::read_dso_measurements),
            functions: d.functions.then(|| ffi::functions_state().into()),
            sessions: d.sessions.then(|| ffi::session_list().into_iter().map(Into::into).collect()),
        }
    })
    .await?;
    put(snapshot.capture);
    put(snapshot.config);
    put(snapshot.traces);
    put(snapshot.view);
    put(snapshot.decoders);
    put(snapshot.device);
    put(snapshot.devices);
    put(snapshot.trigger);
    put(snapshot.glitch);
    put(snapshot.options);
    put(snapshot.probes);
    put(snapshot.measures);
    put(snapshot.functions);
    put(snapshot.sessions);
    Ok(())
}

/// Writes `value` to the surface's `global::<T>()` when it differs.
fn put<T: Default + PartialEq + 'static>(value: Option<T>) {
    let Some(value) = value else { return };
    let signal = global::<T>();
    if signal.with_untracked(|old| *old != value) {
        signal.set(value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(kind: EventKind, code: i64) -> CoreEvent {
        CoreEvent { kind, code, value: 0, text: String::new() }
    }

    #[test]
    fn data_events_mark_the_capture_and_hold_the_batch() {
        let mut d = Dirty::default();
        for _ in 0..1000 {
            d.add(&event(EventKind::ReceivedLength, 0));
            d.add(&event(EventKind::DataUpdated, 0));
        }
        assert!(d.capture && d.decoders && d.high_rate);
        assert!(!d.traces && !d.view && !d.device);
    }

    #[test]
    fn device_messages_mark_everything() {
        let mut d = Dirty::default();
        d.add(&event(EventKind::CoreMessage, 6007)); // DSV_MSG_CURRENT_DEVICE_CHANGED
        assert!(d.device && d.devices && d.traces && d.config && d.view);
        assert!(!d.high_rate);
    }

    #[test]
    fn capture_messages_mark_capture_view_and_decoders() {
        let mut d = Dirty::default();
        d.add(&event(EventKind::CoreMessage, 5006)); // DSV_MSG_END_COLLECT_WORK
        assert!(d.capture && d.view && d.decoders);
        assert!(!d.device && !d.traces);
    }

    #[test]
    fn trigger_changes_mark_only_the_trigger() {
        let mut d = Dirty::default();
        d.add(&event(EventKind::TriggerChanged, 0));
        assert_eq!(d, Dirty { trigger: true, ..Dirty::default() });
    }

    #[test]
    fn option_changes_mark_the_options() {
        let mut d = Dirty::default();
        d.add(&event(EventKind::CoreMessage, 6003)); // DSV_MSG_DEVICE_OPTIONS_UPDATED
        assert!(d.options && d.config && d.traces);
        let mut d = Dirty::default();
        d.add(&event(EventKind::TriggerChanged, 0));
        assert!(!d.options);
        let mut d = Dirty::default();
        d.add(&event(EventKind::DataUpdated, 0));
        assert!(!d.options);
    }

    #[test]
    fn probe_changes_mark_the_probes() {
        let mut d = Dirty::default();
        d.add(&event(EventKind::ProbesChanged, 0));
        assert_eq!(d, Dirty { probes: true, ..Dirty::default() });
        // An auto set moves them between frames.
        let mut d = Dirty::default();
        d.add(&event(EventKind::FrameEnded, 0));
        assert!(d.probes && d.trigger);
        let mut d = Dirty::default();
        d.add(&event(EventKind::DataUpdated, 0));
        assert!(!d.probes);
    }

    #[test]
    fn function_changes_mark_the_functions() {
        let mut d = Dirty::default();
        d.add(&event(EventKind::FunctionsChanged, 0));
        assert_eq!(d, Dirty { functions: true, ..Dirty::default() });
        // Channel lists and device messages reset them.
        let mut d = Dirty::default();
        d.add(&event(EventKind::SignalsChanged, 0));
        assert!(d.functions);
        let mut d = Dirty::default();
        d.add(&event(EventKind::CoreMessage, 6007));
        assert!(d.functions);
        let mut d = Dirty::default();
        d.add(&event(EventKind::DataUpdated, 0));
        assert!(!d.functions);
    }
    #[test]
    fn data_changes_mark_the_glitch_filter() {
        let mut d = Dirty::default();
        d.add(&event(EventKind::DataUpdated, 0));
        assert!(d.glitch);
        let mut d = Dirty::default();
        d.add(&event(EventKind::TriggerChanged, 0));
        assert!(!d.glitch);
    }
    #[test]
    fn session_changes_mark_everything_and_the_list() {
        let mut d = Dirty::default();
        d.add(&event(EventKind::SessionsChanged, 0));
        assert_eq!(d, Dirty::all());
        assert!(d.sessions && d.traces && d.decoders && d.trigger && d.view && d.capture && !d.high_rate);
        // The tabs show whether a capture runs and whether there is data.
        let mut d = Dirty::default();
        d.add(&event(EventKind::DataUpdated, 0));
        assert!(d.sessions);
        let mut d = Dirty::default();
        d.add(&event(EventKind::CoreMessage, 5006)); // DSV_MSG_END_COLLECT_WORK
        assert!(d.sessions);
        // Nothing else touches the list.
        let mut d = Dirty::default();
        d.add(&event(EventKind::TriggerChanged, 0));
        d.add(&event(EventKind::ViewChanged, 0));
        assert!(!d.sessions);
    }
    #[test]
    fn log_batches_append_and_stay_bounded() {
        use crate::log::{Level, LogRecord};
        let record = |i: usize| LogRecord::new(Level::Info, "ui", Some("ops"), format!("m{i}"));
        let mut lines = Vec::new();
        fold_log(&mut lines, (1..=3).map(|i| (i as u64, record(i))).collect());
        fold_log(&mut lines, vec![(4, record(4).with_fields(vec![("ok".into(), serde_json::json!(true))]))]);
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[3].id, 4.0);
        assert_eq!((lines[3].source.as_str(), lines[3].module.as_str(), lines[3].session), ("ui", "ops", -1));
        assert_eq!((lines[3].fields[0].key.as_str(), lines[3].fields[0].value.as_str()), ("ok", "true"));
        let burst = (5..5 + LOG_LINES + 10).map(|i| (i as u64, record(i))).collect();
        fold_log(&mut lines, burst);
        assert_eq!(lines.len(), LOG_LINES);
        assert_eq!(lines[LOG_LINES - 1].id, (4 + LOG_LINES + 10) as f64);
        assert_eq!(lines[0].id, 15.0);
    }
    #[test]
    fn messages_reach_the_log_as_notices() {
        let before = crate::log::last_seq();
        notice(MessageLevel::Warning, "pump test notice");
        let new = crate::log::since(before);
        assert!(new.iter().any(|(_, r)| r.msg == "pump test notice" && r.level == crate::log::Level::Warning && r.module.as_deref() == Some("message")));
    }
    #[test]
    fn messages_are_not_state() {
        let mut d = Dirty::default();
        d.add(&event(EventKind::Message, 2));
        assert!(!d.any());
    }
}
