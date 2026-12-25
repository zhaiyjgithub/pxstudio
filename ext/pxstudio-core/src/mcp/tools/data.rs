//! The data reading tools (design §6.4): `read_edges`, `read_samples` and
//! `count_edges`. They read what the capture holds and never start or change
//! one. The bridge refuses while a capture runs (`captureInProgress`).
use futures_util::{FutureExt, future::BoxFuture};
use serde_json::{Value, json};
use crate::{
    analysis::data::AnalogKind,
    api,
    error::{PxError, PxErrorCode},
    model::TraceKind,
};
use super::{
    Args, Tool,
    util::{as_int, int_list, require_device},
};
type Handler = BoxFuture<'static, Result<Value, PxError>>;
/// `read_edges` returns at most this many edges per call.
const EDGE_LIMIT_DEFAULT: u64 = 1000;
const EDGE_LIMIT_MAX: u64 = 10_000;
/// `read_samples` returns at most this many points (or runs) per channel.
const POINTS_DEFAULT: u64 = 1024;
const POINTS_MAX: u64 = 4096;
/// Added to the description of every tool that runs in a session.
const SESSION: &str = " Optional extra argument `session_id` (integer): the session to run in. When it is not the active session, PXStudio makes it the active one first, as a click on its tab does, which stops the capture of the session that was active.";
fn description(text: &str) -> &'static str {
    Box::leak(format!("{text}{SESSION}").into_boxed_str())
}
pub fn tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "read_edges",
            description: description(
                "List the edges (level changes) of one logic channel in a sample range, in time order. Each edge is `{sample, time_s, level}`, where `level` is the level after the change (true is high). Samples are inclusive; the defaults are the whole capture. At most `limit` edges are returned (default 1000, at most 10000). `total` is the number of edges in the whole range; when `truncated` is true, call again with `start_sample` set to `next_start_sample` to continue; the pages joined are the full list. Errors: `noData` (nothing captured), `channelNotFound`, `invalidRequest` (the range is outside the capture), `captureInProgress`.",
            ),
            schema: read_edges_schema,
            session: true,
            handler: read_edges,
        },
        Tool {
            name: "read_samples",
            description: description(
                "Read channels over a sample range with at most `max_points` points per channel (default 1024, at most 4096). A logic channel is run-length coded: `runs` is `[{start_sample, time_s, level}]`, the level at the start of the range and at each edge; when `truncated` is true, call again with `start_sample` set to that channel's `next_start_sample` to continue. An oscilloscope or analog channel is reduced to `points` of `{start_sample, min, max, avg}` (a min/max envelope), each covering `samples_per_point` samples (1 means every sample); values are mV for an oscilloscope (`unit`), the channel's own unit for analog. Errors: `noData`, `channelNotFound`, `invalidRequest` (the range is outside the capture), `captureInProgress`.",
            ),
            schema: read_samples_schema,
            session: true,
            handler: read_samples,
        },
        Tool {
            name: "count_edges",
            description: description(
                "Count the rising and falling edges of one logic channel in a sample range (inclusive: an edge at `start_sample` counts, and sample 0 is never an edge; the defaults are the whole capture). Result: `rising`, `falling`, `total`. Errors: `noData`, `channelNotFound`, `invalidRequest` (the range is outside the capture), `captureInProgress`.",
            ),
            schema: count_edges_schema,
            session: true,
            handler: count_edges,
        },
    ]
}
// ---- schemas ----
fn sample(description: &str) -> Value {
    json!({ "type": "integer", "minimum": 0, "description": description })
}
fn read_edges_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "channel": { "type": "integer", "minimum": 0, "description": "Index of a logic channel (see get_channels)." },
            "start_sample": sample("First sample of the range. Default 0."),
            "end_sample": sample("Last sample of the range. Default: the last captured sample."),
            "limit": { "type": "integer", "minimum": 1, "maximum": EDGE_LIMIT_MAX, "description": "Most edges to return. Default 1000, at most 10000." },
        },
        "required": ["channel"],
    })
}
fn read_samples_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "channels": { "type": "array", "items": { "type": "integer", "minimum": 0 }, "description": "Channel indices (see get_channels). At least one." },
            "start_sample": sample("First sample of the range. Default 0."),
            "end_sample": sample("Last sample of the range. Default: the last captured sample."),
            "max_points": { "type": "integer", "minimum": 1, "maximum": POINTS_MAX, "description": "Most points (or runs) per channel. Default 1024, at most 4096." },
        },
        "required": ["channels"],
    })
}
fn count_edges_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "channel": { "type": "integer", "minimum": 0, "description": "Index of a logic channel (see get_channels)." },
            "start_sample": sample("First sample of the range. Default 0."),
            "end_sample": sample("Last sample of the range. Default: the last captured sample."),
        },
        "required": ["channel"],
    })
}
// ---- handlers ----
fn read_edges(args: Args) -> Handler {
    read_edges_impl(args).boxed()
}
fn read_samples(args: Args) -> Handler {
    read_samples_impl(args).boxed()
}
fn count_edges(args: Args) -> Handler {
    count_edges_impl(args).boxed()
}
pub(super) fn channel_arg(args: &Args) -> Result<i32, PxError> {
    args.params.get("channel").and_then(as_int).and_then(|c| i32::try_from(c).ok()).ok_or_else(|| PxError::invalid("/channel: expected an integer"))
}
pub(super) fn u64_arg(args: &Args, key: &str) -> Option<u64> {
    args.params.get(key).and_then(as_int).and_then(|v| u64::try_from(v).ok())
}
/// The seconds of `sample`, null when the rate is not known.
pub(super) fn time_s(sample: u64, rate: f64) -> Value {
    if rate > 0.0 { json!(sample as f64 / rate) } else { Value::Null }
}
/// What the capture holds on a logic channel: its sample count and rate. A
/// one-sample read, so that the errors are the bridge's.
pub(super) async fn probe_logic(channel: i32) -> Result<(u64, f64), PxError> {
    let probe = api::logic_runs(channel, 0, 0, 1).await?;
    Ok((probe.sample_count, probe.sample_rate))
}
/// The requested range, the defaults filled in and checked against `n` samples.
pub(super) fn range(args: &Args, n: u64) -> Result<(u64, u64), PxError> {
    let start = u64_arg(args, "start_sample").unwrap_or(0);
    let end = u64_arg(args, "end_sample").unwrap_or(n.saturating_sub(1));
    if start > end {
        return Err(PxError::invalid(format!("start_sample {start} is after end_sample {end}")));
    }
    if end >= n {
        return Err(PxError::invalid(format!("end_sample {end} is outside the capture: samples 0 to {}", n.saturating_sub(1))));
    }
    Ok((start, end))
}
// ---- read_edges ----
async fn read_edges_impl(args: Args) -> Result<Value, PxError> {
    require_device().await?;
    let channel = channel_arg(&args)?;
    let limit = u64_arg(&args, "limit").unwrap_or(EDGE_LIMIT_DEFAULT).clamp(1, EDGE_LIMIT_MAX);
    let (n, rate) = probe_logic(channel).await?;
    let (start, end) = range(&args, n)?;
    // The first run of a read is the level at its first sample, not an edge. Starting
    // one sample early makes an edge at `start` the first one read.
    let from = start.saturating_sub(1);
    let page = api::logic_runs(channel, from, end, limit + 1).await?;
    let edges: Vec<Value> = page
        .runs
        .iter()
        .skip(1)
        .map(|r| json!({ "sample": r.sample, "time_s": time_s(r.sample, rate), "level": r.level }))
        .collect();
    let counted = api::count_edges(channel, from, end).await?;
    let mut result = json!({
        "channel": channel,
        "start_sample": start,
        "end_sample": end,
        "sample_rate": rate,
        "returned": edges.len(),
        "total": counted.total as u64,
        "truncated": page.more,
        "next_start_sample": if page.more { json!(page.next_sample) } else { Value::Null },
    });
    result["edges"] = Value::Array(edges);
    Ok(result)
}
// ---- count_edges ----
async fn count_edges_impl(args: Args) -> Result<Value, PxError> {
    require_device().await?;
    let channel = channel_arg(&args)?;
    let (n, _) = probe_logic(channel).await?;
    let (start, end) = range(&args, n)?;
    // An edge at `start` counts, as in read_edges (the core counts edges after its first sample).
    let c = api::count_edges(channel, start.saturating_sub(1), end).await?;
    if !c.valid {
        return Err(PxError::new(PxErrorCode::NoData, format!("channel {channel} has no data in the range")));
    }
    Ok(json!({
        "channel": channel,
        "start_sample": start,
        "end_sample": end,
        "rising": c.rising as u64,
        "falling": c.falling as u64,
        "total": c.total as u64,
    }))
}
// ---- read_samples ----
async fn read_samples_impl(args: Args) -> Result<Value, PxError> {
    require_device().await?;
    let channels = int_list(&args.params, "channels")?;
    if channels.is_empty() {
        return Err(PxError::invalid("/channels: at least one channel"));
    }
    let max_points = u64_arg(&args, "max_points").unwrap_or(POINTS_DEFAULT).clamp(1, POINTS_MAX);
    let traces = api::traces().await?;
    let mut out = Vec::new();
    let mut bounds: Option<(u64, u64, u64, f64)> = None;
    for channel in channels {
        let Some(trace) = traces.iter().find(|t| t.index == channel) else {
            return Err(PxError::new(PxErrorCode::ChannelNotFound, format!("the device has no channel {channel}")));
        };
        let item = match trace.kind {
            TraceKind::Logic => {
                let (n, rate) = probe_logic(channel).await?;
                let (start, end) = range(&args, n)?;
                bounds = Some((start, end, n, rate));
                let page = api::logic_runs(channel, start, end, max_points).await?;
                let runs: Vec<Value> = page
                    .runs
                    .iter()
                    .map(|r| json!({ "start_sample": r.sample, "time_s": time_s(r.sample, rate), "level": r.level }))
                    .collect();
                json!({
                    "channel": channel,
                    "type": "logic",
                    "runs": runs,
                    "truncated": page.more,
                    "next_start_sample": if page.more { json!(page.next_sample) } else { Value::Null },
                })
            }
            TraceKind::Dso | TraceKind::Analog => {
                // A one-sample read gives the sample count (and the bridge's errors).
                let n = api::analog_block(channel, 0, 0, 1).await?.sample_count;
                let (start, end) = range(&args, n)?;
                let block = api::analog_block(channel, start, end, max_points).await?;
                bounds = Some((start, end, block.sample_count, block.sample_rate));
                let points: Vec<Value> = (0..block.min.len())
                    .map(|i| {
                        json!({
                            "start_sample": start + i as u64 * block.step,
                            "min": block.min[i],
                            "max": block.max[i],
                            "avg": block.avg[i],
                        })
                    })
                    .collect();
                json!({
                    "channel": channel,
                    "type": if block.kind == AnalogKind::Dso { "dso" } else { "analog" },
                    "unit": if block.kind == AnalogKind::Dso { "mV" } else { "" },
                    "samples_per_point": block.step,
                    "points": points,
                })
            }
        };
        out.push(item);
    }
    let (start, end, n, rate) = bounds.unwrap_or_default();
    Ok(json!({ "start_sample": start, "end_sample": end, "sample_count": n, "sample_rate": rate, "channels": out }))
}
