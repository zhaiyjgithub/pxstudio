//! Measurements, cursors and the view (design §6.5): `get_measurements`,
//! `get_dso_measurements`, `dso_auto_set`, the time and Y cursor tools,
//! `set_measure_point`, `clear_measure_point`, `get_view`, `zoom`,
//! `zoom_fit`, `show_region` and `set_scale_offset`.
//! The view is what the user sees: these tools move it.
use futures_util::FutureExt;
use serde_json::{Value, json};
use crate::{api, error::PxError, model::ViewState};
use super::{
    Args,
    shape::*,
    util::require_device,
};
const MOVES_VIEW: &str = " Side effect: the waveform view in the app changes with it.";
pub fn tools() -> Vec<super::Tool> {
    vec![
        tool(
            "get_measurements",
            desc("Read the logic measurements of the measure point (set_measure_point) and of the cursors: pulse width, period, frequency, duty, each with `value`, `unit` and `valid`. Also returns the measure point. Read only.", &[SESSION]),
            true,
            || object(json!({}), &[], true),
            |a| get_measurements(a).boxed(),
        ),
        tool(
            "get_dso_measurements",
            desc("Read the oscilloscope's automatic measurements (frequency, period, duty, rise and fall time, Vpp, RMS, mean, overshoot and others) of each enabled channel; empty outside the dso work mode. Read only.", &[SESSION]),
            true,
            || object(json!({}), &[], true),
            |a| get_dso_measurements(a).boxed(),
        ),
        tool(
            "dso_auto_set",
            desc("Start the oscilloscope's auto set on a channel: it picks the vertical scale, offset and timebase. dso work mode only, and only while a capture runs (`captureNotStarted` otherwise). Changes the channel settings.", &[SESSION]),
            true,
            || object(json!({ "channel": nonneg("The oscilloscope channel (0 or 1).") }), &["channel"], true),
            |a| dso_auto_set(a).boxed(),
        ),
        tool(
            "add_cursor",
            desc("Add a time cursor at a sample. Returns its `key` and the view.", &[MOVES_VIEW, SESSION]),
            true,
            || object(json!({ "sample": nonneg("The sample number.") }), &["sample"], true),
            |a| add_cursor(a).boxed(),
        ),
        tool(
            "move_cursor",
            desc("Move the time cursor `key` to a sample. Returns the view.", &[MOVES_VIEW, SESSION]),
            true,
            || object(json!({ "key": nonneg("The cursor key."), "sample": nonneg("The sample number.") }), &["key", "sample"], true),
            |a| move_cursor(a).boxed(),
        ),
        tool(
            "remove_cursor",
            desc("Remove the time cursor `key`. Returns the view.", &[MOVES_VIEW, SESSION]),
            true,
            || object(json!({ "key": nonneg("The cursor key.") }), &["key"], true),
            |a| remove_cursor(a).boxed(),
        ),
        tool(
            "clear_cursors",
            desc("Remove every time cursor. Returns the view.", &[MOVES_VIEW, SESSION]),
            true,
            || object(json!({}), &[], true),
            |a| clear_cursors(a).boxed(),
        ),
        tool(
            "add_y_cursor",
            desc("Add a Y (voltage) cursor on an enabled analog or oscilloscope channel. Returns its `key` and the view.", &[MOVES_VIEW, SESSION]),
            true,
            || object(json!({ "channel": int("The channel index."), "volts": number("The voltage.") }), &["channel", "volts"], true),
            |a| add_y_cursor(a).boxed(),
        ),
        tool(
            "move_y_cursor",
            desc("Move the Y cursor `key` to a voltage. Returns the view.", &[MOVES_VIEW, SESSION]),
            true,
            || object(json!({ "key": nonneg("The cursor key."), "volts": number("The voltage.") }), &["key", "volts"], true),
            |a| move_y_cursor(a).boxed(),
        ),
        tool(
            "remove_y_cursor",
            desc("Remove the Y cursor `key`. Returns the view.", &[MOVES_VIEW, SESSION]),
            true,
            || object(json!({ "key": nonneg("The cursor key.") }), &["key"], true),
            |a| remove_y_cursor(a).boxed(),
        ),
        tool(
            "clear_y_cursors",
            desc("Remove every Y cursor. Returns the view.", &[MOVES_VIEW, SESSION]),
            true,
            || object(json!({}), &[], true),
            |a| clear_y_cursors(a).boxed(),
        ),
        tool(
            "set_measure_point",
            desc("Measure the pulse on a channel at a sample (get_measurements reads the result). Returns the view.", &[MOVES_VIEW, SESSION]),
            true,
            || object(json!({ "channel": int("The channel index."), "sample": nonneg("The sample number.") }), &["channel", "sample"], true),
            |a| set_measure_point(a).boxed(),
        ),
        tool(
            "clear_measure_point",
            desc("Remove the measure point. Returns the view.", &[MOVES_VIEW, SESSION]),
            true,
            || object(json!({}), &[], true),
            |a| clear_measure_point(a).boxed(),
        ),
        tool(
            "get_view",
            desc("Read the view: width in pixels, scale (seconds per pixel), offset, samples per pixel, the first visible sample, the trigger position, the time and Y cursors (with `time_s`) and the measure point. Read only.", &[SESSION]),
            true,
            || object(json!({}), &[], true),
            |a| get_view(a).boxed(),
        ),
        tool(
            "zoom",
            desc("Zoom the waveform by `steps` (positive: in, negative: out), around pixel `anchor_px` (default: the centre). Returns the view.", &[MOVES_VIEW, SESSION]),
            true,
            || object(json!({ "steps": number("Zoom steps."), "anchor_px": int("The pixel that stays in place.") }), &["steps"], true),
            |a| zoom(a).boxed(),
        ),
        tool(
            "zoom_fit",
            desc("Fit the whole capture into the view. Returns the view.", &[MOVES_VIEW, SESSION]),
            true,
            || object(json!({}), &[], true),
            |a| zoom_fit(a).boxed(),
        ),
        tool(
            "show_region",
            desc("Show samples `start_sample` to `end_sample` in the view, to point the user at what you found. Returns the view.", &[MOVES_VIEW, SESSION]),
            true,
            || object(json!({ "start_sample": nonneg("The first sample."), "end_sample": nonneg("The last sample.") }), &["start_sample", "end_sample"], true),
            |a| show_region(a).boxed(),
        ),
        tool(
            "set_scale_offset",
            desc("Set the scale (seconds per pixel) and the left edge (`offset`, in pixels) of the view. Returns the view.", &[MOVES_VIEW, SESSION]),
            true,
            || object(json!({ "scale": number("Seconds per pixel."), "offset": int("The left edge, in pixels.") }), &["scale", "offset"], true),
            |a| set_scale_offset(a).boxed(),
        ),
    ]
}
/// The view of `v` with the times of the cursors.
async fn shown(v: ViewState) -> Result<Value, PxError> {
    let rate = api::sample_config().await?.sample_rate;
    Ok(view(&v, rate))
}
async fn get_view(_: Args) -> Result<Value, PxError> {
    require_device().await?;
    shown(api::view_state().await?).await
}
async fn get_measurements(_: Args) -> Result<Value, PxError> {
    require_device().await?;
    let list: Vec<Value> = api::measurements()
        .await?
        .iter()
        .map(|m| json!({ "kind": name(&m.kind), "value": m.value, "unit": m.unit, "valid": m.valid }))
        .collect();
    let v = api::view_state().await?;
    let point = shown(v).await?["measure_point"].clone();
    Ok(json!({ "count": list.len(), "measurements": list, "measure_point": point }))
}
async fn get_dso_measurements(_: Args) -> Result<Value, PxError> {
    require_device().await?;
    let list: Vec<Value> = api::dso_measurements()
        .await?
        .iter()
        .map(|m| json!({ "channel": m.channel, "kind": name(&m.kind), "value": m.value }))
        .collect();
    Ok(json!({ "count": list.len(), "measurements": list }))
}
async fn dso_auto_set(args: Args) -> Result<Value, PxError> {
    let channel = opt_i32(&args.params, "channel")?.ok_or_else(|| PxError::invalid("missing channel"))?;
    require_device().await?;
    api::dso_auto_set(channel).await?;
    Ok(json!({ "status": "started", "channel": channel }))
}
async fn add_cursor(args: Args) -> Result<Value, PxError> {
    let sample = req_u64(&args.params, "sample")?;
    require_device().await?;
    let key = api::add_cursor(sample).await?;
    let mut v = shown(api::view_state().await?).await?;
    v["key"] = json!(key);
    Ok(v)
}
async fn move_cursor(args: Args) -> Result<Value, PxError> {
    let (key, sample) = (req_u64(&args.params, "key")?, req_u64(&args.params, "sample")?);
    require_device().await?;
    shown(api::move_cursor(key, sample).await?).await
}
async fn remove_cursor(args: Args) -> Result<Value, PxError> {
    let key = req_u64(&args.params, "key")?;
    require_device().await?;
    shown(api::remove_cursor(key).await?).await
}
async fn clear_cursors(_: Args) -> Result<Value, PxError> {
    require_device().await?;
    shown(api::clear_cursors().await?).await
}
async fn add_y_cursor(args: Args) -> Result<Value, PxError> {
    let channel = opt_i32(&args.params, "channel")?.ok_or_else(|| PxError::invalid("missing channel"))?;
    let volts = req_f64(&args.params, "volts")?;
    require_device().await?;
    let key = api::add_y_cursor(channel, volts).await?;
    let mut v = shown(api::view_state().await?).await?;
    v["key"] = json!(key);
    Ok(v)
}
async fn move_y_cursor(args: Args) -> Result<Value, PxError> {
    let (key, volts) = (req_u64(&args.params, "key")?, req_f64(&args.params, "volts")?);
    require_device().await?;
    shown(api::move_y_cursor(key, volts).await?).await
}
async fn remove_y_cursor(args: Args) -> Result<Value, PxError> {
    let key = req_u64(&args.params, "key")?;
    require_device().await?;
    shown(api::remove_y_cursor(key).await?).await
}
async fn clear_y_cursors(_: Args) -> Result<Value, PxError> {
    require_device().await?;
    shown(api::clear_y_cursors().await?).await
}
async fn set_measure_point(args: Args) -> Result<Value, PxError> {
    let channel = opt_i32(&args.params, "channel")?.ok_or_else(|| PxError::invalid("missing channel"))?;
    let sample = req_u64(&args.params, "sample")?;
    require_device().await?;
    shown(api::set_measure_point(channel, sample).await?).await
}
async fn clear_measure_point(_: Args) -> Result<Value, PxError> {
    require_device().await?;
    shown(api::clear_measure_point().await?).await
}
async fn zoom(args: Args) -> Result<Value, PxError> {
    let steps = req_f64(&args.params, "steps")?;
    let anchor = opt_i32(&args.params, "anchor_px")?;
    require_device().await?;
    shown(api::zoom(steps, anchor).await?).await
}
async fn zoom_fit(_: Args) -> Result<Value, PxError> {
    require_device().await?;
    shown(api::zoom_fit().await?).await
}
async fn show_region(args: Args) -> Result<Value, PxError> {
    let (start, end) = (req_u64(&args.params, "start_sample")?, req_u64(&args.params, "end_sample")?);
    require_device().await?;
    shown(api::show_region(start, end).await?).await
}
async fn set_scale_offset(args: Args) -> Result<Value, PxError> {
    let scale = req_f64(&args.params, "scale")?;
    let offset = req_int(&args.params, "offset")?;
    require_device().await?;
    shown(api::set_scale_offset(scale, offset).await?).await
}
