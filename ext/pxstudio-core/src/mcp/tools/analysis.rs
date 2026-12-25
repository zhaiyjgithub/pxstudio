//! The waveform analysis tools (design §6.7) and the job tools: `analyze_signal`,
//! `find_glitches`, `find_stalls`, `find_jitter`, `measure_delay`, `check_setup_hold`,
//! `estimate_baud_rate`, `analyze_protocol`, `analyze_dso`, `locate`, `get_job`, `cancel_job`.
//!
//! The computation is in `crate::analysis`; this file reads the runs from the bridge in chunks
//! (one core call per chunk of at most 1M runs, so the core thread and the UI are free between
//! chunks), turns the results into JSON and decides whether a scan is a job. A scan runs on a
//! thread of its own, so the request's worker can wait for it without blocking the executor.
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use futures_util::{FutureExt, future::BoxFuture};
use serde_json::{Map, Value, json};

use crate::{
    analysis::{
        baud::estimate_baud_rate,
        common::{EdgeFilter, Summary, ns},
        data::{LogicRuns, Run},
        dso::{DsoStats, dso_stats, fft_peaks},
        signal::{HIST_BINS, analyze_signal, find_glitches, find_jitter, find_stalls, hist_bounds_ns},
        timing::{check_setup_hold, measure_delay},
    },
    api,
    error::{PxError, PxErrorCode},
    mcp::jobs,
    model::{AnnotationQuery, TraceKind},
};

use super::{
    Args, Tool,
    data::{channel_arg, probe_logic, range, time_s, u64_arg},
    util::{as_int, bool_arg, f64_arg, require_device, str_arg},
};

type Handler = BoxFuture<'static, Result<Value, PxError>>;

/// Result lists have at most this many entries unless `limit` says otherwise.
const LIMIT_DEFAULT: u64 = 200;
const LIMIT_MAX: u64 = 2000;
/// Runs per read of the bridge (its own limit).
const CHUNK: u64 = 1_000_000;
/// A scan of more edges than this is estimated to take over two seconds: it becomes a job.
pub const JOB_EDGES: f64 = 50_000_000.0;
/// Settings for the tests, which have no capture long enough to need a job: a smaller chunk
/// (0: the usual), a pause before each chunk, and a lower edge count above which a scan is a
/// job (0: the usual). Nothing else touches them.
#[doc(hidden)]
pub static TEST_CHUNK: AtomicU64 = AtomicU64::new(0);
#[doc(hidden)]
pub static TEST_CHUNK_PAUSE_MS: AtomicU64 = AtomicU64::new(0);
#[doc(hidden)]
pub static TEST_JOB_EDGES: AtomicU64 = AtomicU64::new(0);
/// The first read of a scan, to estimate its edges from.
const PROBE_RUNS: u64 = 10_000;
/// `analyze_dso` reads at most this many points one by one.
const DSO_POINTS: u64 = 1_000_000;
/// `locate` shows a single sample with this many samples on each side.
const SINGLE_MARGIN: u64 = 32;
/// `analyze_protocol` reads at most this many annotations to find the gaps between frames.
const ANNOTATION_SCAN_MAX: u64 = 200_000;

const SESSION: &str = " Optional extra argument `session_id` (integer): the session to run in. When it is not the active session, PXStudio makes it the active one first, as a click on its tab does, which stops the capture of the session that was active.";
const SCAN: &str = " Only reads the capture. A scan of more than about 50 million edges (or with `background: true`) does not wait: the result is `{job_id, state: \"running\"}`, and `get_job` returns its progress and, when `state` is `done`, the same result as `result`; `cancel_job` stops it. Results hold at most `limit` entries (default 200, at most 2000) with `total` and `truncated`. Errors: `noData`, `channelNotFound` (not an enabled logic channel), `invalidRequest` (range outside the capture), `captureInProgress`, `sessionBusy` (4 jobs already run).";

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
            name: "analyze_signal",
            description: description(
                "Statistics of logic channels over a sample range (default the whole capture): per channel the edge counts, `frequency_hz` and `period_s` (min, max, mean, std; between rising edges, or falling when there are fewer than two rising), `duty_cycle` (high time over total time), `high_width_s` and `low_width_s` of the complete pulses, `pulse_histogram` (16 logarithmic bins of pulse width, bin i from 10^(i/2) ns) and `longest_idle` (the longest stretch without an edge, the ends of the range included). Times are seconds; positions are `sample` and `time_s`.",
                &[SCAN, SESSION],
            ),
            schema: analyze_signal_schema,
            session: true,
            handler: analyze_signal_tool,
        },
        Tool {
            name: "find_glitches",
            description: description(
                "List the pulses of a logic channel that are narrower than `max_width_ns` (strictly), high or low, in time order, each with `sample`, `time_s`, `width_ns`, `width_samples` and `level` (true: a high pulse). A stretch cut by the start or end of the range is not a pulse.",
                &[SCAN, SESSION],
            ),
            schema: find_glitches_schema,
            session: true,
            handler: find_glitches_tool,
        },
        Tool {
            name: "find_stalls",
            description: description(
                "List the stretches of a logic channel without an edge that last at least `min_duration_ns`, in time order: `sample`, `time_s`, `duration_s`, `level`, and `open_start` / `open_end` when the stretch touches the range's start or end (the signal may have been still for longer). A signal with no edge at all is one stall over the whole range.",
                &[SCAN, SESSION],
            ),
            schema: find_stalls_schema,
            session: true,
            handler: find_stalls_tool,
        },
        Tool {
            name: "find_jitter",
            description: description(
                "Period jitter of a logic channel: the periods between rising edges (falling when there are fewer than two rising) with `period_s` (min, max, mean, std) and `peak_to_peak_s`, and the periods that differ from the mean by more than `tolerance_percent` (default 10): `sample` and `time_s` of the edge that ends the period, `period_s` and the signed `deviation_percent`. Reads the range twice.",
                &[SCAN, SESSION],
            ),
            schema: find_jitter_schema,
            session: true,
            handler: find_jitter_tool,
        },
        Tool {
            name: "measure_delay",
            description: description(
                "The delay from the edges of `from_channel` (`from_edge`: rising, falling or any; default any) to the next edge of `to_channel` (`to_edge`) at the same sample or later and before the next `from_channel` edge. Result: `from_edges`, `matched`, `unmatched` (no `to` edge in time), `delay_s` (min, max, mean, std) and `worst`, the `limit` longest delays (`from_sample`, `to_sample`, `delay_s`).",
                &[SCAN, SESSION],
            ),
            schema: measure_delay_schema,
            session: true,
            handler: measure_delay_tool,
        },
        Tool {
            name: "check_setup_hold",
            description: description(
                "Checks the data channel against the clock channel's edges (`clock_edge`: rising, falling or any; default rising). For each clock edge, setup is the time since the last data edge before it and hold the time to the next data edge (at the same sample or later). A time shorter than `setup_ns` / `hold_ns` is a violation; a time that cannot be read (no data edge on that side in the range) is not. Result: `clock_edges`, `passed`, `violation_count`, `setup_s` and `hold_s` (min, max, mean, std of the times read; a hold time that was long enough before the next data edge is not read) and `violations`: `clock_sample`, `time_s`, `setup_s`, `hold_s`, `setup_violated`, `hold_violated`.",
                &[SCAN, SESSION],
            ),
            schema: check_setup_hold_schema,
            session: true,
            handler: check_setup_hold_tool,
        },
        Tool {
            name: "estimate_baud_rate",
            description: description(
                "Estimate the baud rate of a serial logic channel from its pulse widths: the shortest cluster of widths is the bit width. Result: `baud`, `bit_s`, `nearest_standard` (of 300 to 3000000), `deviation_percent` from it, `confidence` (0 to 1: how tight the cluster is, times the share of pulses that are a whole number of bits long) and the pulse counts. `estimate` is null with a `reason` when there are fewer than two complete pulses.",
                &[SCAN, SESSION],
            ),
            schema: estimate_baud_schema,
            session: true,
            handler: estimate_baud_tool,
        },
        Tool {
            name: "analyze_protocol",
            description: description(
                "Statistics of a decoder's annotations (use the id from get_analyzers): the count of each annotation row, which rows are errors (a title with error, warning, nack, parity, checksum, crc, framing, overrun or invalid), the first `limit` annotations of those rows, and the gaps between annotations (`frame_gaps`: count, min, max, mean, std, the largest). Reads at most 200000 annotations for the gaps. Fails with `sessionBusy` while the decoder runs (call wait_analyzers) and `decoderNotFound` for an unknown id.",
                &[SESSION],
            ),
            schema: analyze_protocol_schema,
            session: true,
            handler: analyze_protocol_tool,
        },
        Tool {
            name: "analyze_dso",
            description: description(
                "Voltage statistics of an oscilloscope channel over a sample range (default the whole capture): `vpp_mv`, `min_mv`, `max_mv`, `mean_mv`, `rms_mv`, the high and low levels, `overshoot_percent` and `undershoot_percent`, `rise_s` and `fall_s` (10% to 90% of the amplitude: count, min, max, mean, std) and `fft_peaks` (the `peaks` strongest, default 5: `frequency_hz`, `amplitude_mv`; computed here from the points, a Hann-windowed FFT of at most 65536 points). A range of at most 1000000 samples is read point by point (`exact` true). A longer one is read as a 1000000-point envelope: only the voltage extremes and the mean are given, with `exact` false, and no edge times or peaks. Errors: `noData`, `channelNotFound` (not an enabled oscilloscope channel), `invalidRequest`.",
                &[SESSION],
            ),
            schema: analyze_dso_schema,
            session: true,
            handler: analyze_dso_tool,
        },
        Tool {
            name: "locate",
            description: description(
                "Show a sample range in the UI: the view scrolls and zooms to `start_sample` to `end_sample` (default: just `start_sample`, shown with 32 samples on each side), and with `add_cursors` true two time cursors are added at its ends (one if they are the same sample). This changes what the user sees. Result: `view` (`offset_samples`, `samples_per_pixel`, `scale`, `width`, `cursors`) and `cursor_keys` added. Errors: `noData`, `invalidRequest` (range outside the capture).",
                &[SESSION],
            ),
            schema: locate_schema,
            session: true,
            handler: locate_tool,
        },
        Tool {
            name: "get_job",
            description: description(
                "The state of a job started by another tool: `state` (running, done, failed, cancelled), `progress` (0 to 1), `elapsed_s`, and `result` when done or `error` (`code`, `message`) when failed. With `wait_seconds` (default 0, at most 300) it waits that long for the job to end first. A finished job is kept for 10 minutes. Unknown or expired ids are `invalidRequest`.",
                &[],
            ),
            schema: get_job_schema,
            session: false,
            handler: get_job_tool,
        },
        Tool {
            name: "cancel_job",
            description: description(
                "Stop a running job. The job is `cancelled` at once and its work ends within a moment. `cancelled` in the result says whether this call stopped it; a job that already ended is left as it is. Unknown or expired ids are `invalidRequest`.",
                &[],
            ),
            schema: cancel_job_schema,
            session: false,
            handler: cancel_job_tool,
        },
    ]
}

// ---- schemas ----

fn sample(description: &str) -> Value {
    json!({ "type": "integer", "minimum": 0, "description": description })
}

/// The properties every scan tool has.
fn scan_props(extra: Value) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("start_sample".into(), sample("First sample of the range. Default 0."));
    m.insert("end_sample".into(), sample("Last sample of the range. Default: the last captured sample."));
    m.insert(
        "limit".into(),
        json!({ "type": "integer", "minimum": 1, "maximum": LIMIT_MAX, "description": "Most entries in a result list. Default 200, at most 2000." }),
    );
    m.insert("background".into(), json!({ "type": "boolean", "description": "Run as a job and return its job_id at once, however short. Default false." }));
    if let Value::Object(e) = extra {
        m.extend(e);
    }
    m
}

fn channel_prop(text: &str) -> Value {
    json!({ "type": "integer", "minimum": 0, "description": text })
}

fn scan_schema(extra: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": scan_props(extra), "required": required })
}

fn analyze_signal_schema() -> Value {
    scan_schema(
        json!({ "channels": { "type": "array", "items": { "type": "integer", "minimum": 0 }, "description": "Logic channel indices (see get_channels). At least one." } }),
        &["channels"],
    )
}
fn find_glitches_schema() -> Value {
    scan_schema(
        json!({
            "channel": channel_prop("Index of a logic channel."),
            "max_width_ns": { "type": "number", "minimum": 0, "description": "Pulses narrower than this many nanoseconds are glitches." },
        }),
        &["channel", "max_width_ns"],
    )
}
fn find_stalls_schema() -> Value {
    scan_schema(
        json!({
            "channel": channel_prop("Index of a logic channel."),
            "min_duration_ns": { "type": "number", "minimum": 0, "description": "Stretches without an edge of at least this many nanoseconds are stalls." },
        }),
        &["channel", "min_duration_ns"],
    )
}
fn find_jitter_schema() -> Value {
    scan_schema(
        json!({
            "channel": channel_prop("Index of a logic channel."),
            "tolerance_percent": { "type": "number", "minimum": 0, "description": "Periods further than this from the mean are listed. Default 10." },
        }),
        &["channel"],
    )
}
fn edge_prop(text: &str) -> Value {
    json!({ "type": "string", "enum": ["rising", "falling", "any"], "description": text })
}
fn measure_delay_schema() -> Value {
    scan_schema(
        json!({
            "from_channel": channel_prop("Index of the logic channel the delay starts at."),
            "from_edge": edge_prop("Which edges of from_channel. Default any."),
            "to_channel": channel_prop("Index of the logic channel the delay ends at."),
            "to_edge": edge_prop("Which edges of to_channel. Default any."),
        }),
        &["from_channel", "to_channel"],
    )
}
fn check_setup_hold_schema() -> Value {
    scan_schema(
        json!({
            "clock_channel": channel_prop("Index of the clock channel."),
            "clock_edge": edge_prop("Which clock edges. Default rising."),
            "data_channel": channel_prop("Index of the data channel."),
            "setup_ns": { "type": "number", "minimum": 0, "description": "Least time the data is stable before the clock edge, in nanoseconds." },
            "hold_ns": { "type": "number", "minimum": 0, "description": "Least time the data is stable after the clock edge, in nanoseconds." },
        }),
        &["clock_channel", "data_channel", "setup_ns", "hold_ns"],
    )
}
fn estimate_baud_schema() -> Value {
    scan_schema(json!({ "channel": channel_prop("Index of a logic channel.") }), &["channel"])
}
fn analyze_protocol_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "analyzer_id": { "type": "string", "description": "The decoder's instance id (see get_analyzers)." },
            "limit": { "type": "integer", "minimum": 1, "maximum": LIMIT_MAX, "description": "Most error annotations to list. Default 200, at most 2000." },
        },
        "required": ["analyzer_id"],
    })
}
fn analyze_dso_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "channel": channel_prop("Index of an oscilloscope channel."),
            "start_sample": sample("First sample of the range. Default 0."),
            "end_sample": sample("Last sample of the range. Default: the last captured sample."),
            "peaks": { "type": "integer", "minimum": 0, "maximum": 50, "description": "Most FFT peaks to return. Default 5." },
        },
        "required": ["channel"],
    })
}
fn locate_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "start_sample": sample("First sample to show."),
            "end_sample": sample("Last sample to show. Default: start_sample."),
            "add_cursors": { "type": "boolean", "description": "Add a time cursor at each end. Default false." },
        },
        "required": ["start_sample"],
    })
}
fn get_job_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "job_id": { "type": "string", "description": "The id a tool returned." },
            "wait_seconds": { "type": "integer", "minimum": 0, "maximum": 300, "description": "Wait this long for the job to end. Default 0." },
        },
        "required": ["job_id"],
    })
}
fn cancel_job_schema() -> Value {
    json!({ "type": "object", "properties": { "job_id": { "type": "string", "description": "The id a tool returned." } }, "required": ["job_id"] })
}

// ---- reading runs in chunks ----

/// What a scan runs with: the flag that ends it, where it reports progress, and the first error
/// a reader met (a scan's iterators end at an error; the scan then looks here).
#[derive(Clone)]
pub struct Env {
    cancel: Arc<AtomicBool>,
    progress: Arc<dyn Fn(f64) + Send + Sync>,
    error: Arc<Mutex<Option<PxError>>>,
    chunk: u64,
}

impl Env {
    pub fn new(cancel: Arc<AtomicBool>, progress: Arc<dyn Fn(f64) + Send + Sync>) -> Self {
        Self { cancel, progress, error: Arc::new(Mutex::new(None)), chunk: test_chunk() }
    }
    fn fail(&self, e: PxError) {
        self.error.lock().unwrap_or_else(|x| x.into_inner()).get_or_insert(e);
    }
    /// The error a reader ended with, if any.
    pub fn check(&self) -> Result<(), PxError> {
        match self.error.lock().unwrap_or_else(|x| x.into_inner()).take() {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }
    /// A reader of `channel` over the request's range. It reports progress from `base` over `span`
    /// of the whole (a span of 0: none).
    fn reader(&self, channel: i32, req: &Req, base: f64, span: f64) -> RunReader<Box<dyn FnMut(u64, u64, u64) -> Result<LogicRuns, PxError>>> {
        let fetch: Box<dyn FnMut(u64, u64, u64) -> Result<LogicRuns, PxError>> =
            Box::new(move |from, end, max| futures_executor::block_on(api::logic_runs(channel, from, end, max)));
        RunReader::new(fetch, req.start, req.end, self.clone(), base, span)
    }
}

/// The runs of a range, read from the bridge a chunk at a time. The first run is the level at the
/// range's start, the rest are the edges. It ends early at an error or when the scan is cancelled,
/// and the cause goes to [`Env::check`].
pub struct RunReader<F> {
    fetch: F,
    start: u64,
    end: u64,
    env: Env,
    base: f64,
    span: f64,
    buf: std::vec::IntoIter<Run>,
    /// The sample of the next edge, when a chunk ended before the range did.
    resume: Option<u64>,
    started: bool,
    done: bool,
}

impl<F: FnMut(u64, u64, u64) -> Result<LogicRuns, PxError>> RunReader<F> {
    pub fn new(fetch: F, start: u64, end: u64, env: Env, base: f64, span: f64) -> Self {
        Self { fetch, start, end, env, base, span, buf: Vec::new().into_iter(), resume: None, started: false, done: false }
    }
    fn stop(&mut self, e: PxError) -> Option<Run> {
        self.env.fail(e);
        self.done = true;
        None
    }
}

impl<F: FnMut(u64, u64, u64) -> Result<LogicRuns, PxError>> Iterator for RunReader<F> {
    type Item = Run;
    fn next(&mut self) -> Option<Run> {
        loop {
            if let Some(r) = self.buf.next() {
                return Some(r);
            }
            if self.done {
                return None;
            }
            if self.env.cancel.load(Ordering::SeqCst) {
                return self.stop(PxError::new(PxErrorCode::Cancelled, "the scan was cancelled"));
            }
            let pause = TEST_CHUNK_PAUSE_MS.load(Ordering::Relaxed);
            if pause > 0 {
                std::thread::sleep(Duration::from_millis(pause));
            }
            // A chunk after the first starts one sample before the edge it continues at, so that
            // its first run is the level before that edge (dropped) and the edge is the second.
            let from = self.resume.map_or(self.start, |s| s - 1);
            let page = match (self.fetch)(from, self.end, self.env.chunk.max(2)) {
                Ok(p) => p,
                Err(e) => return self.stop(e),
            };
            let skip = usize::from(self.started);
            self.started = true;
            let runs: Vec<Run> = page.runs.into_iter().skip(skip).collect();
            if page.more {
                if page.next_sample <= from {
                    return self.stop(PxError::new(PxErrorCode::InternalError, "the bridge's run reading did not advance"));
                }
                self.resume = Some(page.next_sample);
            } else {
                self.done = true;
            }
            if self.span > 0.0 {
                let at = if self.done { self.end + 1 } else { page.next_sample };
                let fraction = (at - self.start) as f64 / (self.end - self.start + 1) as f64;
                (self.env.progress)(self.base + self.span * fraction.clamp(0.0, 1.0));
            }
            self.buf = runs.into_iter();
        }
    }
}

// ---- running a scan ----

/// What a scan needs: the validated request.
#[derive(Clone)]
pub struct Req {
    channels: Vec<i32>,
    start: u64,
    end: u64,
    rate: f64,
    limit: usize,
    params: Map<String, Value>,
}

type Scan = fn(&Env, &Req) -> Result<Value, PxError>;

/// The part of every scan result that says what was scanned.
fn base(req: &Req) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("start_sample".into(), json!(req.start));
    m.insert("end_sample".into(), json!(req.end));
    m.insert("sample_rate".into(), json!(req.rate));
    m
}

/// Whether a scan of about `edges` edges is a job.
pub fn needs_job(edges: f64) -> bool {
    let limit = TEST_JOB_EDGES.load(Ordering::Relaxed);
    edges > if limit > 0 { limit as f64 } else { JOB_EDGES }
}

fn test_chunk() -> u64 {
    match TEST_CHUNK.load(Ordering::Relaxed) {
        0 => CHUNK,
        c => c,
    }
}

/// The edges of `channel` in the range, exactly when they fit one probe and extrapolated from
/// the probe otherwise.
async fn estimate_edges(channel: i32, start: u64, end: u64) -> Result<f64, PxError> {
    let page = api::logic_runs(channel, start, end, PROBE_RUNS).await?;
    if !page.more {
        return Ok(page.runs.len().saturating_sub(1) as f64);
    }
    let covered = page.next_sample.saturating_sub(start).max(1) as f64;
    Ok(PROBE_RUNS as f64 * (end - start + 1) as f64 / covered)
}

/// Checks the request against the capture, then runs `scan` inline or as a job.
async fn run_scan(args: Args, kind: &'static str, channels: Vec<i32>, scan: Scan) -> Result<Value, PxError> {
    require_device().await?;
    let mut counts = None;
    for &c in &channels {
        counts = Some(probe_logic(c).await?);
    }
    let (n, rate) = counts.ok_or_else(|| PxError::invalid("at least one channel"))?;
    let (start, end) = range(&args, n)?;
    let limit = u64_arg(&args, "limit").unwrap_or(LIMIT_DEFAULT).clamp(1, LIMIT_MAX) as usize;
    let req = Req { channels, start, end, rate, limit, params: args.params.clone() };
    let mut estimate = 0.0;
    for &c in &req.channels {
        estimate += estimate_edges(c, start, end).await?;
    }
    if bool_arg(&args.params, "background").unwrap_or(false) || needs_job(estimate) {
        let id = jobs::spawn(kind, move |h| {
            let env = Env::new(h.cancel_flag(), h.progress_fn());
            let result = scan(&env, &req);
            env.check()?;
            result
        })?;
        return Ok(json!({
            "job_id": id,
            "state": "running",
            "kind": kind,
            "estimated_edges": estimate,
            "message": "the scan runs as a job: get_job returns its progress and result, cancel_job stops it",
        }));
    }
    // On a thread of its own: the scan blocks on the core, and this worker is inside an executor.
    let (tx, rx) = futures_channel::oneshot::channel();
    let env = Env::new(args.cancel.clone(), Arc::new(|_| {}));
    std::thread::Builder::new()
        .name(format!("pxstudio-scan-{kind}"))
        .spawn(move || {
            let result = scan(&env, &req).and_then(|v| env.check().map(|()| v));
            let _ = tx.send(result);
        })
        .map_err(|e| PxError::new(PxErrorCode::InternalError, format!("cannot start a scan thread: {e}")))?;
    rx.await.unwrap_or_else(|_| Err(PxError::new(PxErrorCode::InternalError, "the scan failed unexpectedly")))
}

fn channel_of(args: &Args, key: &str) -> Result<i32, PxError> {
    args.params.get(key).and_then(as_int).and_then(|c| i32::try_from(c).ok()).ok_or_else(|| PxError::invalid(format!("/{key}: expected an integer")))
}

fn edge_of(params: &Map<String, Value>, key: &str, default: EdgeFilter) -> EdgeFilter {
    match str_arg(params, key) {
        Some("rising") => EdgeFilter::Rising,
        Some("falling") => EdgeFilter::Falling,
        Some("any") => EdgeFilter::Any,
        _ => default,
    }
}

// ---- JSON of the results ----

fn num(params: &Map<String, Value>, key: &str) -> f64 {
    f64_arg(params, key).unwrap_or(0.0)
}

/// A summary of values in samples as seconds.
fn summary_s(s: &Option<Summary>, rate: f64) -> Value {
    match s {
        Some(s) => json!({ "count": s.count, "min_s": s.min / rate, "max_s": s.max / rate, "mean_s": s.mean / rate, "std_s": s.std / rate }),
        None => Value::Null,
    }
}

fn pos(sample: u64, rate: f64) -> Value {
    json!({ "sample": sample, "time_s": time_s(sample, rate) })
}

/// `{"sample", "time_s", ...extra}`.
fn at(sample: u64, rate: f64, extra: Value) -> Value {
    let mut v = pos(sample, rate);
    if let (Some(o), Value::Object(e)) = (v.as_object_mut(), extra) {
        o.extend(e);
    }
    v
}

fn finish(mut m: Map<String, Value>, list_key: &str, list: Vec<Value>, total: u64) -> Value {
    m.insert("total".into(), json!(total));
    m.insert("truncated".into(), json!(total > list.len() as u64));
    m.insert(list_key.into(), Value::Array(list));
    Value::Object(m)
}

// ---- analyze_signal ----

fn analyze_signal_tool(args: Args) -> Handler {
    async move {
        let channels = super::util::int_list(&args.params, "channels")?;
        if channels.is_empty() {
            return Err(PxError::invalid("/channels: at least one channel"));
        }
        run_scan(args, "analyze_signal", channels, analyze_signal_scan).await
    }
    .boxed()
}

fn analyze_signal_scan(env: &Env, req: &Req) -> Result<Value, PxError> {
    let m = req.channels.len() as f64;
    let mut out = Vec::new();
    for (i, &channel) in req.channels.iter().enumerate() {
        let reader = env.reader(channel, req, i as f64 / m, 1.0 / m);
        let s = analyze_signal(reader, req.start, req.end, req.rate);
        env.check()?;
        let rate = req.rate;
        let histogram: Vec<Value> = (0..HIST_BINS)
            .map(|b| {
                let (lower, upper) = hist_bounds_ns(b);
                json!({ "lower_ns": lower, "upper_ns": upper, "count": s.histogram[b] })
            })
            .collect();
        out.push(json!({
            "channel": channel,
            "samples": s.samples,
            "edges": s.edges,
            "rising": s.rising,
            "falling": s.falling,
            "frequency_hz": s.period.map(|p| rate / p.mean),
            "period_s": summary_s(&s.period, rate),
            "period_edge": s.period_edge.map(|e| e.name()),
            "duty_cycle": s.duty(),
            "high_width_s": summary_s(&s.high_width, rate),
            "low_width_s": summary_s(&s.low_width, rate),
            "pulse_histogram": histogram,
            "longest_idle": s.longest_idle.map(|i| at(i.start, rate, json!({ "duration_s": i.len as f64 / rate, "level": i.level }))),
        }));
    }
    let total = out.len() as u64;
    Ok(finish(base(req), "channels", out, total))
}

// ---- find_glitches, find_stalls ----

fn find_glitches_tool(args: Args) -> Handler {
    async move {
        let channel = channel_arg_of(&args)?;
        run_scan(args, "find_glitches", vec![channel], find_glitches_scan).await
    }
    .boxed()
}

fn channel_arg_of(args: &Args) -> Result<i32, PxError> {
    if args.params.contains_key("channel") { channel_arg(args) } else { channel_of(args, "channel") }
}

fn find_glitches_scan(env: &Env, req: &Req) -> Result<Value, PxError> {
    let channel = req.channels[0];
    let max_width_ns = num(&req.params, "max_width_ns");
    let reader = env.reader(channel, req, 0.0, 1.0);
    let found = find_glitches(reader, req.start, req.end, req.rate, max_width_ns, req.limit);
    env.check()?;
    let list: Vec<Value> = found
        .items
        .iter()
        .map(|g| at(g.start, req.rate, json!({ "width_ns": ns(g.width as f64, req.rate), "width_samples": g.width, "level": g.level })))
        .collect();
    let mut m = base(req);
    m.insert("channel".into(), json!(channel));
    m.insert("max_width_ns".into(), json!(max_width_ns));
    Ok(finish(m, "glitches", list, found.total))
}

fn find_stalls_tool(args: Args) -> Handler {
    async move {
        let channel = channel_arg_of(&args)?;
        run_scan(args, "find_stalls", vec![channel], find_stalls_scan).await
    }
    .boxed()
}

fn find_stalls_scan(env: &Env, req: &Req) -> Result<Value, PxError> {
    let channel = req.channels[0];
    let min_ns = num(&req.params, "min_duration_ns");
    let reader = env.reader(channel, req, 0.0, 1.0);
    let found = find_stalls(reader, req.start, req.end, req.rate, min_ns, req.limit);
    env.check()?;
    let list: Vec<Value> = found
        .items
        .iter()
        .map(|s| {
            at(
                s.start,
                req.rate,
                json!({ "duration_s": s.len as f64 / req.rate, "duration_samples": s.len, "level": s.level, "open_start": s.open_start, "open_end": s.open_end }),
            )
        })
        .collect();
    let mut m = base(req);
    m.insert("channel".into(), json!(channel));
    m.insert("min_duration_ns".into(), json!(min_ns));
    Ok(finish(m, "stalls", list, found.total))
}

// ---- find_jitter ----

fn find_jitter_tool(args: Args) -> Handler {
    async move {
        let channel = channel_arg_of(&args)?;
        run_scan(args, "find_jitter", vec![channel], find_jitter_scan).await
    }
    .boxed()
}

fn find_jitter_scan(env: &Env, req: &Req) -> Result<Value, PxError> {
    let channel = req.channels[0];
    let tolerance = f64_arg(&req.params, "tolerance_percent").unwrap_or(10.0);
    let mut pass = 0.0;
    let found = find_jitter(
        || {
            let r = env.reader(channel, req, pass * 0.5, 0.5);
            pass += 1.0;
            r
        },
        req.start,
        req.end,
        req.rate,
        tolerance,
        req.limit,
    );
    env.check()?;
    let mut m = base(req);
    m.insert("channel".into(), json!(channel));
    m.insert("tolerance_percent".into(), json!(tolerance));
    let Some(j) = found else {
        m.insert("period_s".into(), Value::Null);
        m.insert("reason".into(), json!("fewer than two edges of one direction in the range"));
        return Ok(finish(m, "outliers", Vec::new(), 0));
    };
    m.insert("edge".into(), json!(j.edge.name()));
    m.insert("period_s".into(), summary_s(&Some(j.periods), req.rate));
    m.insert("frequency_hz".into(), json!(req.rate / j.periods.mean));
    m.insert("peak_to_peak_s".into(), json!((j.periods.max - j.periods.min) / req.rate));
    let list: Vec<Value> = j
        .outliers
        .items
        .iter()
        .map(|o| at(o.sample, req.rate, json!({ "period_s": o.period as f64 / req.rate, "deviation_percent": o.deviation_percent })))
        .collect();
    Ok(finish(m, "outliers", list, j.outliers.total))
}

// ---- measure_delay, check_setup_hold ----

fn measure_delay_tool(args: Args) -> Handler {
    async move {
        let (from, to) = (channel_of(&args, "from_channel")?, channel_of(&args, "to_channel")?);
        run_scan(args, "measure_delay", vec![from, to], measure_delay_scan).await
    }
    .boxed()
}

fn measure_delay_scan(env: &Env, req: &Req) -> Result<Value, PxError> {
    let (from, to) = (req.channels[0], req.channels[1]);
    let (from_edge, to_edge) = (edge_of(&req.params, "from_edge", EdgeFilter::Any), edge_of(&req.params, "to_edge", EdgeFilter::Any));
    let r = measure_delay(env.reader(from, req, 0.0, 1.0), from_edge, env.reader(to, req, 0.0, 0.0), to_edge, req.start, req.end, req.limit);
    env.check()?;
    let rate = req.rate;
    let mut m = base(req);
    m.insert("from_channel".into(), json!(from));
    m.insert("to_channel".into(), json!(to));
    m.insert("from_edges".into(), json!(r.from_edges));
    m.insert("matched".into(), json!(r.matched));
    m.insert("unmatched".into(), json!(r.unmatched));
    m.insert("delay_s".into(), summary_s(&r.delay, rate));
    let worst: Vec<Value> = r
        .worst
        .iter()
        .map(|w| json!({ "from_sample": w.from_sample, "from_time_s": time_s(w.from_sample, rate), "to_sample": w.to_sample, "delay_s": w.delay as f64 / rate }))
        .collect();
    Ok(finish(m, "worst", worst, r.matched))
}

fn check_setup_hold_tool(args: Args) -> Handler {
    async move {
        let (clock, data) = (channel_of(&args, "clock_channel")?, channel_of(&args, "data_channel")?);
        run_scan(args, "check_setup_hold", vec![clock, data], check_setup_hold_scan).await
    }
    .boxed()
}

fn check_setup_hold_scan(env: &Env, req: &Req) -> Result<Value, PxError> {
    let (clock, data) = (req.channels[0], req.channels[1]);
    let edge = edge_of(&req.params, "clock_edge", EdgeFilter::Rising);
    let (setup_ns, hold_ns) = (num(&req.params, "setup_ns"), num(&req.params, "hold_ns"));
    let rate = req.rate;
    // The requirements in samples.
    let to_samples = |t_ns: f64| t_ns * rate / 1e9;
    let r = check_setup_hold(
        env.reader(clock, req, 0.0, 1.0),
        edge,
        env.reader(data, req, 0.0, 0.0),
        req.start,
        req.end,
        to_samples(setup_ns),
        to_samples(hold_ns),
        req.limit,
    );
    env.check()?;
    let list: Vec<Value> = r
        .violations
        .items
        .iter()
        .map(|v| {
            at(
                v.clock_sample,
                rate,
                json!({
                    "clock_sample": v.clock_sample,
                    "setup_s": v.setup.map(|s| s as f64 / rate),
                    "hold_s": v.hold.map(|h| h as f64 / rate),
                    "setup_violated": v.setup_violated,
                    "hold_violated": v.hold_violated,
                    "prev_data_sample": v.prev_data,
                    "next_data_sample": v.next_data,
                }),
            )
        })
        .collect();
    let mut m = base(req);
    m.insert("clock_channel".into(), json!(clock));
    m.insert("data_channel".into(), json!(data));
    m.insert("setup_ns".into(), json!(setup_ns));
    m.insert("hold_ns".into(), json!(hold_ns));
    m.insert("clock_edges".into(), json!(r.clock_edges));
    m.insert("passed".into(), json!(r.passed));
    m.insert("violation_count".into(), json!(r.violations.total));
    m.insert("setup_s".into(), summary_s(&r.setup, rate));
    m.insert("hold_s".into(), summary_s(&r.hold, rate));
    Ok(finish(m, "violations", list, r.violations.total))
}

// ---- estimate_baud_rate ----

fn estimate_baud_tool(args: Args) -> Handler {
    async move {
        let channel = channel_arg_of(&args)?;
        run_scan(args, "estimate_baud_rate", vec![channel], estimate_baud_scan).await
    }
    .boxed()
}

fn estimate_baud_scan(env: &Env, req: &Req) -> Result<Value, PxError> {
    let channel = req.channels[0];
    let found = estimate_baud_rate(env.reader(channel, req, 0.0, 1.0), req.start, req.end, req.rate);
    env.check()?;
    let mut m = base(req);
    m.insert("channel".into(), json!(channel));
    match found {
        Some(e) => {
            m.insert(
                "estimate".into(),
                json!({
                    "baud": e.baud,
                    "bit_s": e.bit_samples / req.rate,
                    "bit_samples": e.bit_samples,
                    "nearest_standard": e.nearest_standard,
                    "deviation_percent": e.deviation_percent,
                    "confidence": e.confidence,
                    "pulses": e.pulses,
                    "cluster_pulses": e.cluster_pulses,
                    "cluster_min_samples": e.cluster_min,
                    "cluster_max_samples": e.cluster_max,
                }),
            );
        }
        None => {
            m.insert("estimate".into(), Value::Null);
            m.insert("reason".into(), json!("fewer than two complete pulses, or no group of equal widths is large enough"));
        }
    }
    Ok(Value::Object(m))
}

// ---- analyze_protocol ----

/// Words in a row's title that mark it as errors.
const PROBLEM_WORDS: [&str; 8] = ["error", "warn", "nack", "parity", "checksum", "crc", "framing", "overrun"];

fn is_problem_row(title: &str) -> bool {
    let t = title.to_lowercase();
    PROBLEM_WORDS.iter().any(|w| t.contains(w)) || t.contains("invalid")
}

fn analyze_protocol_tool(args: Args) -> Handler {
    analyze_protocol_impl(args).boxed()
}

async fn analyze_protocol_impl(args: Args) -> Result<Value, PxError> {
    require_device().await?;
    let id = str_arg(&args.params, "analyzer_id").ok_or_else(|| PxError::invalid("/analyzer_id: expected a string"))?.to_string();
    let limit = u64_arg(&args, "limit").unwrap_or(LIMIT_DEFAULT).clamp(1, LIMIT_MAX) as u32;
    let decoders = api::decoders().await?;
    let d = decoders
        .iter()
        .find(|d| d.instance_id == id)
        .ok_or_else(|| PxError::new(PxErrorCode::DecoderNotFound, format!("no decoder has the id {id}")))?;
    if d.running || (d.progress < 1.0 && d.error.is_none() && !d.missing_channels) {
        return Err(PxError::new(PxErrorCode::SessionBusy, "the decoder is still running: call wait_analyzers, then try again"));
    }
    if d.missing_channels {
        return Err(PxError::new(PxErrorCode::InvalidState, "a required channel of the decoder is not assigned, so it did not decode"));
    }
    let status = api::capture_status().await?;
    if !status.have_data {
        return Err(PxError::new(PxErrorCode::NoData, "there is no captured data"));
    }
    let rate = status.sample_rate;
    let rows: Vec<Value> = d
        .rows
        .iter()
        .map(|r| json!({ "index": r.index, "title": r.title, "count": r.count, "error_row": is_problem_row(&r.title) }))
        .collect();
    // The annotations of the error rows.
    let mut problems = Vec::new();
    let mut problem_total = 0u64;
    for row in d.rows.iter().filter(|r| is_problem_row(&r.title) && r.count > 0.0) {
        problem_total += row.count as u64;
        let room = limit as usize - problems.len().min(limit as usize);
        if room == 0 {
            continue;
        }
        let page = api::annotations(AnnotationQuery {
            instance_id: id.clone(),
            row: Some(row.index),
            limit: Some(room as u32),
            order: Some("time".into()),
            ..Default::default()
        })
        .await?;
        for a in page.items {
            let start = a.start as u64;
            problems.push(at(start, rate, json!({ "end_sample": a.end as u64, "row": row.title, "text": a.texts.first().cloned().unwrap_or_default() })));
        }
    }
    // The gaps between annotations, from all rows merged in time order.
    let mut gaps = crate::analysis::common::Welford::default();
    let mut largest: Option<(f64, f64)> = None;
    let (mut offset, mut scanned) = (0u64, 0u64);
    let mut total: u64;
    let mut reach: Option<f64> = None;
    loop {
        let page = api::annotations(AnnotationQuery {
            instance_id: id.clone(),
            offset: Some(offset as f64),
            limit: Some(10_000),
            order: Some("time".into()),
            ..Default::default()
        })
        .await?;
        total = page.total as u64;
        if page.items.is_empty() {
            break;
        }
        for a in &page.items {
            if let Some(end) = reach {
                let gap = a.start - end;
                if gap > 0.0 {
                    gaps.push(gap);
                    if largest.is_none_or(|(g, _)| gap > g) {
                        largest = Some((gap, end));
                    }
                }
            }
            reach = Some(reach.map_or(a.end, |r| r.max(a.end)));
        }
        scanned += page.items.len() as u64;
        offset += page.items.len() as u64;
        if scanned >= total || scanned >= ANNOTATION_SCAN_MAX {
            break;
        }
    }
    Ok(json!({
        "analyzer_id": id,
        "decoder": d.name,
        "decoder_error": d.error,
        "sample_rate": rate,
        "annotation_count": total,
        "rows": rows,
        "error_annotation_count": problem_total,
        "error_annotations": problems,
        "error_annotations_truncated": problem_total > problems.len() as u64,
        "frame_gaps": {
            "count": gaps.count(),
            "stats_s": gaps.summary().map(|s| json!({ "min_s": s.min / rate, "max_s": s.max / rate, "mean_s": s.mean / rate, "std_s": s.std / rate })),
            "largest": largest.map(|(g, end)| at(end as u64, rate, json!({ "gap_s": g / rate, "gap_samples": g }))),
            "annotations_scanned": scanned,
            "scan_truncated": scanned < total,
        },
    }))
}

// ---- analyze_dso ----

fn analyze_dso_tool(args: Args) -> Handler {
    analyze_dso_impl(args).boxed()
}

fn stats_json(s: &DsoStats) -> Value {
    json!({
        "points": s.points,
        "vpp_mv": s.vpp_mv,
        "min_mv": s.min_mv,
        "max_mv": s.max_mv,
        "mean_mv": s.mean_mv,
        "rms_mv": s.rms_mv,
        "high_level_mv": s.top_mv,
        "low_level_mv": s.base_mv,
        "overshoot_percent": s.overshoot_percent,
        "undershoot_percent": s.undershoot_percent,
        "rise_s": summary_plain(&s.rise_s),
        "fall_s": summary_plain(&s.fall_s),
    })
}

/// A summary whose values are already in seconds.
fn summary_plain(s: &Option<Summary>) -> Value {
    match s {
        Some(s) => json!({ "count": s.count, "min_s": s.min, "max_s": s.max, "mean_s": s.mean, "std_s": s.std }),
        None => Value::Null,
    }
}

async fn analyze_dso_impl(args: Args) -> Result<Value, PxError> {
    require_device().await?;
    let channel = channel_of(&args, "channel")?;
    let peaks = u64_arg(&args, "peaks").unwrap_or(5).min(50) as usize;
    let traces = api::traces().await?;
    match traces.iter().find(|t| t.index == channel) {
        Some(t) if t.kind == TraceKind::Dso => {}
        _ => return Err(PxError::new(PxErrorCode::ChannelNotFound, format!("no oscilloscope channel has the index {channel}"))),
    }
    let n = api::analog_block(channel, 0, 0, 1).await?.sample_count;
    let (start, end) = range(&args, n)?;
    let len = end - start + 1;
    let block = api::analog_block(channel, start, end, DSO_POINTS).await?;
    let exact = len <= DSO_POINTS && block.step == 1;
    let rate = block.sample_rate;
    let mut result = json!({
        "channel": channel,
        "start_sample": start,
        "end_sample": end,
        "sample_rate": rate,
        "samples": len,
        "exact": exact,
    });
    let values = &block.avg;
    // Seconds per point: a point of an envelope covers `step` samples.
    let point_rate = rate / block.step.max(1) as f64;
    let Some(mut stats) = dso_stats(values, point_rate) else {
        return Err(PxError::new(PxErrorCode::NoData, format!("channel {channel} has no data in the range")));
    };
    if !exact {
        // The envelope's extremes are the capture's; the rest comes from the block means.
        stats.min_mv = block.min.iter().copied().fold(f64::INFINITY, f64::min);
        stats.max_mv = block.max.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        stats.vpp_mv = stats.max_mv - stats.min_mv;
        stats.rise_s = None;
        stats.fall_s = None;
        stats.overshoot_percent = 0.0;
        stats.undershoot_percent = 0.0;
    }
    if let (Some(o), Value::Object(s)) = (result.as_object_mut(), stats_json(&stats)) {
        o.extend(s);
    }
    let spectrum = if exact { fft_peaks(values, rate, peaks) } else { Vec::new() };
    result["fft_peaks"] = spectrum.iter().map(|p| json!({ "frequency_hz": p.frequency_hz, "amplitude_mv": p.amplitude_mv })).collect();
    result["fft_points"] = json!(if exact { values.len().min(crate::analysis::dso::FFT_MAX) } else { 0 });
    if !exact {
        result["note"] = json!("the range is longer than 1000000 samples: only the voltage extremes and the mean are exact; use a shorter range for rms, edge times, overshoot and the spectrum");
    }
    Ok(result)
}

// ---- locate ----

fn locate_tool(args: Args) -> Handler {
    locate_impl(args).boxed()
}

async fn locate_impl(args: Args) -> Result<Value, PxError> {
    require_device().await?;
    let status = api::capture_status().await?;
    if !status.have_data {
        return Err(PxError::new(PxErrorCode::NoData, "there is no captured data"));
    }
    let n = status.samples as u64;
    let start = u64_arg(&args, "start_sample").ok_or_else(|| PxError::invalid("/start_sample: expected a non-negative integer"))?;
    let end = u64_arg(&args, "end_sample").unwrap_or(start);
    if start > end {
        return Err(PxError::invalid(format!("start_sample {start} is after end_sample {end}")));
    }
    if end >= n {
        return Err(PxError::invalid(format!("end_sample {end} is outside the capture: samples 0 to {}", n.saturating_sub(1))));
    }
    // The view needs a region of at least two samples: a single sample is shown with some around it.
    let (from, to) = if start == end { (start.saturating_sub(SINGLE_MARGIN), (end + SINGLE_MARGIN).min(n - 1)) } else { (start, end) };
    api::show_region(from, to).await?;
    let mut keys = Vec::new();
    if bool_arg(&args.params, "add_cursors").unwrap_or(false) {
        keys.push(api::add_cursor(start).await?);
        if end != start {
            keys.push(api::add_cursor(end).await?);
        }
    }
    let view = api::view_state().await?;
    Ok(json!({
        "start_sample": start,
        "end_sample": end,
        "cursor_keys": keys,
        "view": {
            "offset_samples": view.offset_samples,
            "samples_per_pixel": view.samples_per_pixel,
            "scale": view.scale,
            "width": view.width,
            "cursors": view.cursors.iter().map(|c| json!({ "key": c.key, "sample": c.sample })).collect::<Vec<_>>(),
        },
    }))
}

// ---- get_job, cancel_job ----

fn job_id(args: &Args) -> Result<String, PxError> {
    str_arg(&args.params, "job_id").map(str::to_string).ok_or_else(|| PxError::invalid("/job_id: expected a string"))
}

fn unknown_job(id: &str) -> PxError {
    PxError::invalid(format!("no job has the id {id} (a finished job is forgotten after 10 minutes)"))
}

fn get_job_tool(args: Args) -> Handler {
    async move {
        let id = job_id(&args)?;
        let wait = u64_arg(&args, "wait_seconds").unwrap_or(0).min(300);
        let info = if wait == 0 {
            jobs::jobs().get(&id)
        } else {
            jobs::jobs().wait(&id, Duration::from_secs(wait), &args.cancel)
        };
        Ok(info.ok_or_else(|| unknown_job(&id))?.to_json())
    }
    .boxed()
}

fn cancel_job_tool(args: Args) -> Handler {
    async move {
        let id = job_id(&args)?;
        let (info, cancelled) = jobs::jobs().cancel(&id).ok_or_else(|| unknown_job(&id))?;
        let mut v = info.to_json();
        v["cancelled"] = json!(cancelled);
        Ok(v)
    }
    .boxed()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::data::Run;

    fn env() -> Env {
        Env::new(Arc::new(AtomicBool::new(false)), Arc::new(|_| {}))
    }

    /// A fake of the bridge's `logic_runs` over a signal that starts low and has an edge at each of `edges`.
    fn bridge(edges: Vec<u64>, calls: Arc<Mutex<Vec<(u64, u64, u64)>>>) -> impl FnMut(u64, u64, u64) -> Result<LogicRuns, PxError> {
        move |from, end, max| {
            calls.lock().unwrap().push((from, end, max));
            let level_at = |s: u64| edges.iter().filter(|&&e| e <= s).count() % 2 == 1;
            let mut runs = vec![Run { sample: from, level: level_at(from) }];
            let (mut more, mut next) = (false, 0);
            for &e in edges.iter().filter(|&&e| e > from && e <= end) {
                if runs.len() as u64 >= max {
                    more = true;
                    next = e;
                    break;
                }
                runs.push(Run { sample: e, level: level_at(e) });
            }
            Ok(LogicRuns { runs, more, next_sample: next, sample_count: 100_000, sample_rate: 1e6 })
        }
    }

    fn req(start: u64, end: u64) -> Req {
        Req { channels: vec![0], start, end, rate: 1e6, limit: 200, params: Map::new() }
    }

    #[test]
    fn chunked_reading_gives_the_same_runs_as_one_read() {
        let edges: Vec<u64> = (1..=1000).map(|i| i * 7).collect();
        let calls = Arc::new(Mutex::new(Vec::new()));
        let whole: Vec<Run> = {
            let mut env = env();
            env.chunk = 100_000;
            RunReader::new(bridge(edges.clone(), calls.clone()), 0, 9999, env, 0.0, 0.0).collect()
        };
        assert_eq!(whole.len(), 1001);
        assert_eq!(whole[0], Run { sample: 0, level: false });
        for chunk in [2, 3, 10, 999, 1000, 1001] {
            let mut e = env();
            e.chunk = chunk;
            let calls = Arc::new(Mutex::new(Vec::new()));
            let runs: Vec<Run> = RunReader::new(bridge(edges.clone(), calls.clone()), 0, 9999, e.clone(), 0.0, 0.0).collect();
            assert_eq!(runs, whole, "chunk {chunk}");
            assert!(e.check().is_ok());
            let calls = calls.lock().unwrap();
            assert!(calls.iter().all(|c| c.2 == chunk), "{calls:?}");
        }
    }

    #[test]
    fn a_range_not_at_zero_starts_with_its_level() {
        let edges = vec![10, 20, 30, 40];
        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut e = env();
        e.chunk = 2;
        let runs: Vec<Run> = RunReader::new(bridge(edges, calls), 25, 99, e, 0.0, 0.0).collect();
        assert_eq!(runs, vec![Run { sample: 25, level: false }, Run { sample: 30, level: true }, Run { sample: 40, level: false }]);
    }

    #[test]
    fn a_cancelled_scan_ends_with_cancelled_and_an_error_ends_it_too() {
        let flag = Arc::new(AtomicBool::new(false));
        let e = Env::new(flag.clone(), Arc::new(|_| {}));
        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut r = RunReader::new(bridge((1..100).map(|i| i * 5).collect(), calls), 0, 999, { let mut x = e.clone(); x.chunk = 10; x }, 0.0, 0.0);
        for _ in 0..12 {
            assert!(r.next().is_some());
        }
        flag.store(true, Ordering::SeqCst);
        // Buffered runs may still come; the end is the error.
        let _ = r.by_ref().count();
        assert_eq!(e.check().unwrap_err().code, PxErrorCode::Cancelled);

        let e = env();
        let fail = |_: u64, _: u64, _: u64| Err(PxError::new(PxErrorCode::NoData, "gone"));
        assert_eq!(RunReader::new(fail, 0, 9, e.clone(), 0.0, 0.0).count(), 0);
        assert_eq!(e.check().unwrap_err().code, PxErrorCode::NoData);
        assert!(e.check().is_ok(), "the error is taken once");
    }

    #[test]
    fn progress_follows_the_chunks() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s = seen.clone();
        let mut e = Env::new(Arc::new(AtomicBool::new(false)), Arc::new(move |p| s.lock().unwrap().push(p)));
        e.chunk = 51;
        let calls = Arc::new(Mutex::new(Vec::new()));
        let n = RunReader::new(bridge((1..=200).map(|i| i * 5).collect(), calls), 0, 1099, e, 0.5, 0.5).count();
        assert_eq!(n, 201);
        let seen = seen.lock().unwrap();
        assert!(seen.windows(2).all(|w| w[0] <= w[1]), "{seen:?}");
        assert!(seen[0] > 0.5 && *seen.last().unwrap() == 1.0, "{seen:?}");
    }

    #[test]
    fn the_scans_on_a_fake_signal() {
        // A square wave of 20 samples (1 MHz sample rate: 20 us), 5 high, 20 cycles, with a 2-sample glitch.
        let mut edges = Vec::new();
        for c in 0..20u64 {
            edges.push(c * 20 + 15);
            edges.push(c * 20 + 20);
        }
        edges.pop();
        let mut r = req(0, 399);
        r.params = json!({ "max_width_ns": 3000.0, "min_duration_ns": 1e9, "tolerance_percent": 10.0 }).as_object().unwrap().clone();
        // The scans read through the real bridge (tests/mcp_analysis.rs); here the reader feeds the pure part.
        let e = env();
        let reader = RunReader::new(bridge(edges.clone(), Arc::new(Mutex::new(Vec::new()))), 0, 399, e.clone(), 0.0, 0.0);
        let s = analyze_signal(reader, 0, 399, 1e6);
        assert!(e.check().is_ok());
        assert_eq!((s.rising, s.falling), (20, 19));
        assert_eq!(s.high_width.unwrap().mean, 5.0);
        assert_eq!(base(&r)["sample_rate"], json!(1e6));
    }

    #[test]
    fn the_job_threshold() {
        assert!(!needs_job(JOB_EDGES));
        assert!(needs_job(JOB_EDGES + 1.0));
        assert!(!needs_job(0.0));
    }

    #[test]
    fn problem_rows() {
        for t in ["Errors", "Warnings", "NACK", "Parity error", "Checksum", "CRC", "Framing", "Overrun", "Invalid frame"] {
            assert!(is_problem_row(t), "{t}");
        }
        for t in ["RX data", "Bits", "Address read", "START"] {
            assert!(!is_problem_row(t), "{t}");
        }
    }

    #[test]
    fn every_schema_accepts_its_example_and_refuses_a_bad_one() {
        use super::super::validate;
        let ok = [
            (analyze_signal_schema(), json!({ "channels": [0, 1], "limit": 5, "background": true })),
            (find_glitches_schema(), json!({ "channel": 0, "max_width_ns": 50 })),
            (find_stalls_schema(), json!({ "channel": 0, "min_duration_ns": 1e6, "start_sample": 0 })),
            (find_jitter_schema(), json!({ "channel": 0, "tolerance_percent": 5 })),
            (measure_delay_schema(), json!({ "from_channel": 0, "to_channel": 1, "from_edge": "rising" })),
            (check_setup_hold_schema(), json!({ "clock_channel": 0, "data_channel": 1, "setup_ns": 1, "hold_ns": 1 })),
            (estimate_baud_schema(), json!({ "channel": 3 })),
            (analyze_protocol_schema(), json!({ "analyzer_id": "uart-1" })),
            (analyze_dso_schema(), json!({ "channel": 0, "peaks": 3 })),
            (locate_schema(), json!({ "start_sample": 5, "add_cursors": true })),
            (get_job_schema(), json!({ "job_id": "job-1", "wait_seconds": 5 })),
            (cancel_job_schema(), json!({ "job_id": "job-1" })),
        ];
        for (schema, args) in &ok {
            assert!(validate(schema, args).is_ok(), "{args}");
        }
        let bad = [
            (analyze_signal_schema(), json!({})),
            (analyze_signal_schema(), json!({ "channels": [0], "limit": 2001 })),
            (find_glitches_schema(), json!({ "channel": 0 })),
            (measure_delay_schema(), json!({ "from_channel": 0, "to_channel": 1, "to_edge": "up" })),
            (locate_schema(), json!({})),
            (get_job_schema(), json!({ "job_id": "j", "wait_seconds": 301 })),
            (cancel_job_schema(), json!({})),
        ];
        for (schema, args) in &bad {
            assert!(validate(schema, args).is_err(), "{args}");
        }
    }

    #[test]
    fn tool_names_are_unique_and_described() {
        let t = tools();
        let mut names: Vec<_> = t.iter().map(|x| x.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), t.len());
        assert!(t.iter().all(|x| !x.description.is_empty()));
    }
}
