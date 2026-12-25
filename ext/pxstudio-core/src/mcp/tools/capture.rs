//! `get_devices`, `get_channels`, `get_capture_status`, `start_capture`,
//! `stop_capture` and `wait_capture` (design §5). Argument names and result
//! fields are PXTOOL's (`rpc_dispatcher.cpp`); what differs is in
//! `README.md`.
use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
use futures_util::{FutureExt, future::BoxFuture};
use serde_json::{Map, Value, json};
use crate::{
    api,
    error::{PxError, PxErrorCode},
    model::{CaptureState, CollectMode, DeviceOption, DeviceOptionKind, DeviceOptionValue, TraceKind, WorkMode},
};
use super::{
    Args,
    util::{as_int, bool_arg, f64_arg, int_list, require_device, state_code, state_name, status_json, str_arg},
};
type Handler = BoxFuture<'static, Result<Value, PxError>>;
pub fn get_devices(args: Args) -> Handler {
    get_devices_impl(args).boxed()
}
pub fn get_channels(args: Args) -> Handler {
    get_channels_impl(args).boxed()
}
pub fn get_capture_status(args: Args) -> Handler {
    get_capture_status_impl(args).boxed()
}
pub fn start_capture(args: Args) -> Handler {
    start_capture_impl(args).boxed()
}
pub fn stop_capture(args: Args) -> Handler {
    stop_capture_impl(args).boxed()
}
pub fn wait_capture(args: Args) -> Handler {
    wait_capture_impl(args).boxed()
}
// ---- get_devices ----
async fn get_devices_impl(_args: Args) -> Result<Value, PxError> {
    let devices = api::devices().await?;
    let current = api::current_device().await?;
    let list: Vec<Value> = devices
        .iter()
        .map(|d| {
            let mut item = json!({ "id": d.id, "display_name": d.name, "is_active": d.active });
            if let (true, Some(c)) = (d.active, &current) {
                item["driver_name"] = json!(c.driver);
                item["path"] = json!(c.path);
                item["is_hardware"] = json!(c.is_hardware);
                item["is_demo"] = json!(c.is_demo);
                item["is_file"] = json!(c.is_file);
                item["work_mode"] = json!(format!("{:?}", c.work_mode).to_lowercase());
            }
            item
        })
        .collect();
    let count = list.len();
    Ok(super::util::with_text(Value::Array(list), json!({ "count": count })))
}
// ---- get_channels ----
async fn get_channels_impl(_args: Args) -> Result<Value, PxError> {
    require_device().await?;
    let traces = api::traces().await?;
    let list: Vec<Value> = traces
        .iter()
        .map(|t| {
            // PXTOOL's ChannelType: Logic 0, Analog 1, Dso 2.
            let kind = match t.kind {
                TraceKind::Logic => 0,
                TraceKind::Analog => 1,
                TraceKind::Dso => 2,
            };
            json!({ "index": t.index, "name": t.name, "type": kind, "enabled": t.enabled })
        })
        .collect();
    let count = list.len();
    Ok(super::util::with_text(Value::Array(list), json!({ "count": count })))
}
// ---- get_capture_status ----
async fn get_capture_status_impl(_args: Args) -> Result<Value, PxError> {
    require_device().await?;
    let s = api::capture_status().await?;
    let config = api::sample_config().await?;
    let decoders = api::decoders().await?;
    let glitch = api::glitch_state().await?;
    let mut v = status_json(&s);
    v["is_instant"] = json!(s.instant);
    v["have_view_data"] = json!(s.have_data);
    v["have_decoded_result"] = json!(!decoders.is_empty() && decoders.iter().all(|d| !d.running && d.progress >= 1.0));
    v["is_glitch_filter_active"] = json!(glitch.applied);
    v["decoding"] = json!(s.decoding);
    v["captures"] = json!(s.captures);
    v["sample_limit"] = json!(config.sample_limit);
    v["collect_mode"] = json!(config.collect_mode.raw());
    v["repeat_interval"] = json!(config.repeat_interval);
    Ok(v)
}
// ---- stop_capture ----
async fn stop_capture_impl(_args: Args) -> Result<Value, PxError> {
    require_device().await?;
    api::stop_capture().await?;
    let s = api::capture_status().await?;
    Ok(json!({ "stopped": true, "state": state_code(s.state), "state_name": state_name(s.state) }))
}
// ---- wait_capture ----
async fn wait_capture_impl(args: Args) -> Result<Value, PxError> {
    require_device().await?;
    let timeout = match f64_arg(&args.params, "timeoutSeconds") {
        None => 300.0,
        Some(t) if t.is_finite() && t >= 0.0 => t,
        Some(_) => return Err(PxError::invalid("/timeoutSeconds: must be 0 or more")),
    };
    let started = Instant::now();
    let mut status = api::capture_status().await?;
    if !status.state.is_running() {
        match status.state {
            CaptureState::Empty => {
                return Err(PxError::new(PxErrorCode::CaptureNotStarted, "no capture has been started"));
            }
            CaptureState::Paused => {
                return Err(PxError::new(PxErrorCode::InvalidState, "the capture is paused"));
            }
            _ => {}
        }
    }
    while status.state.is_running() {
        if args.cancel.load(Ordering::SeqCst) {
            return Err(PxError::new(PxErrorCode::Cancelled, "the client left"));
        }
        if started.elapsed().as_secs_f64() > timeout {
            return Err(PxError::new(PxErrorCode::SessionBusy, "timed out waiting for the capture"));
        }
        // This runs on a request thread of its own: a plain sleep blocks nobody.
        std::thread::sleep(Duration::from_millis(100));
        status = api::capture_status().await?;
    }
    if status.state == CaptureState::Error {
        return Err(PxError::new(PxErrorCode::DeviceError, "the capture ended with an error"));
    }
    let mut v = status_json(&status);
    v["waited_ms"] = json!(started.elapsed().as_millis() as u64);
    Ok(v)
}
// ---- start_capture ----
/// What `start_capture` asks for, checked before anything is changed.
#[derive(Debug, Default)]
struct Plan {
    digital: Vec<i32>,
    analog: Vec<i32>,
    sample_rate: Option<u64>,
    threshold_volts: Option<f64>,
    rle: bool,
    presets: Vec<(&'static str, String)>,
    duration_s: Option<f64>,
    sample_count: Option<u64>,
    manual: bool,
    capture_ratio: Option<u8>,
    repeat_interval: Option<f64>,
}
fn object<'a>(params: &'a Map<String, Value>, key: &str) -> Option<&'a Map<String, Value>> {
    params.get(key).and_then(Value::as_object)
}
fn positive(v: Option<f64>, what: &str) -> Result<Option<f64>, PxError> {
    match v {
        Some(x) if !(x.is_finite() && x > 0.0) => Err(PxError::invalid(format!("{what} must be above 0"))),
        other => Ok(other),
    }
}
/// Reads and checks the configuration; fails with `configNotSupported` for
/// what PXTOOL also refuses (glitch filters, disk cache and stream buffers,
/// a trigger) and `invalidRequest` for values out of range.
fn plan(params: &Map<String, Value>) -> Result<Plan, PxError> {
    let mut plan = Plan::default();
    let empty = Map::new();
    let logic = object(params, "logicDeviceConfiguration").unwrap_or(&empty);
    let capture = object(params, "captureConfiguration").unwrap_or(&empty);
    plan.digital = int_list(logic, "digitalChannels")?;
    plan.analog = int_list(logic, "analogChannels")?;
    if let Some(rate) = logic.get("digitalSampleRate").and_then(as_int) {
        if rate < 1 {
            return Err(PxError::invalid("/logicDeviceConfiguration/digitalSampleRate: must be above 0"));
        }
        plan.sample_rate = Some(rate as u64);
    }
    plan.threshold_volts = logic.get("digitalThresholdVolts").and_then(Value::as_f64).filter(|v| *v != 0.0);
    plan.rle = bool_arg(logic, "rleEnabled").unwrap_or(false);
    for (key, option) in [
        ("thresholdPreset", "threshold"),
        ("operationMode", "operation_mode"),
        ("bufferOptions", "buffer_options"),
        ("digitalFilter", "filter"),
        ("channelMode", "channel_mode"),
    ] {
        if let Some(text) = str_arg(logic, key).filter(|t| !t.is_empty()) {
            plan.presets.push((option, text.to_string()));
        }
    }
    if logic.get("glitchFilters").and_then(Value::as_array).is_some_and(|a| !a.is_empty()) {
        return Err(PxError::new(PxErrorCode::ConfigNotSupported, "glitchFilters are not supported by start_capture"));
    }
    if bool_arg(logic, "diskCacheEnabled").unwrap_or(false)
        || str_arg(logic, "diskCachePath").is_some_and(|p| !p.is_empty())
        || f64_arg(logic, "streamBufferSizeGB").is_some_and(|v| v > 0.0)
        || f64_arg(logic, "streamMemBufferSizeGB").is_some_and(|v| v > 0.0)
    {
        return Err(PxError::new(
            PxErrorCode::ConfigNotSupported,
            "disk cache and stream buffer settings are not supported by start_capture",
        ));
    }
    if let Some(trigger) = object(capture, "digitalCaptureMode") {
        if trigger.get("triggerChannelIndex").and_then(as_int).is_some_and(|i| i >= 0) {
            return Err(PxError::new(
                PxErrorCode::ConfigNotSupported,
                "a trigger cannot be set through start_capture",
            ));
        }
    }
    if let Some(timed) = object(capture, "timedCaptureMode") {
        plan.duration_s = positive(f64_arg(timed, "durationSeconds"), "/captureConfiguration/timedCaptureMode/durationSeconds")?;
    }
    if let Some(manual) = object(capture, "manualCaptureMode") {
        plan.manual = true;
        if let Some(n) = manual.get("sampleCount").and_then(as_int) {
            if n < 1 {
                return Err(PxError::invalid("/captureConfiguration/manualCaptureMode/sampleCount: must be above 0"));
            }
            plan.sample_count = Some(n as u64);
        }
    }
    if let Some(ratio) = capture.get("captureRatio").and_then(as_int) {
        if !(0..=100).contains(&ratio) {
            return Err(PxError::invalid("/captureConfiguration/captureRatio: must be from 0 to 100"));
        }
        plan.capture_ratio = Some(ratio as u8);
    }
    plan.repeat_interval = positive(f64_arg(capture, "repeatIntervalSeconds").filter(|v| *v != 0.0), "/captureConfiguration/repeatIntervalSeconds")?;
    Ok(plan)
}
async fn option(id: &str) -> Result<DeviceOption, PxError> {
    api::device_options()
        .await?
        .into_iter()
        .find(|o| o.id == id)
        .ok_or_else(|| PxError::new(PxErrorCode::ConfigNotSupported, format!("the device has no `{id}` option")))
}
async fn set_number(id: &str, value: f64) -> Result<(), PxError> {
    let o = option(id).await?;
    if o.kind != DeviceOptionKind::Number {
        return Err(PxError::new(PxErrorCode::ConfigInvalid, format!("`{id}` is not a number option")));
    }
    api::set_device_option(id.to_string(), DeviceOptionValue { number_value: Some(value), ..Default::default() }).await
}
/// Sets a choice option by a choice's id or its label (any case).
async fn set_choice(id: &str, wanted: &str) -> Result<(), PxError> {
    let o = option(id).await?;
    if o.kind != DeviceOptionKind::Choice {
        return Err(PxError::new(PxErrorCode::ConfigInvalid, format!("`{id}` is not a choice option")));
    }
    let hit = o
        .choices
        .iter()
        .find(|c| c.id == wanted)
        .or_else(|| o.choices.iter().find(|c| c.id.eq_ignore_ascii_case(wanted) || c.label.eq_ignore_ascii_case(wanted)));
    let Some(choice) = hit else {
        let all: Vec<&str> = o.choices.iter().map(|c| c.id.as_str()).collect();
        return Err(PxError::new(
            PxErrorCode::ConfigInvalid,
            format!("`{id}` takes one of {}, not `{wanted}`", all.join(", ")),
        ));
    };
    api::set_device_option(id.to_string(), DeviceOptionValue { choice_value: Some(choice.id.clone()), ..Default::default() }).await
}
/// Enables exactly the listed channels (the listed ones first, so the
/// device never has none).
async fn select_channels(digital: &[i32], analog: &[i32]) -> Result<(), PxError> {
    if digital.is_empty() && analog.is_empty() {
        return Ok(());
    }
    if !digital.is_empty() && require_device().await?.work_mode != WorkMode::Logic {
        api::set_work_mode(WorkMode::Logic).await?;
    }
    let traces = api::traces().await?;
    for (list, logic) in [(digital, true), (analog, false)] {
        for index in list {
            let ok = traces.iter().any(|t| t.index == *index && (t.kind == TraceKind::Logic) == logic);
            if !ok {
                let kind = if logic { "digital" } else { "analog" };
                return Err(PxError::new(PxErrorCode::ChannelNotFound, format!("no {kind} channel {index} in the device's current mode")));
            }
        }
    }
    let wanted = |i: i32| digital.contains(&i) || analog.contains(&i);
    for t in traces.iter().filter(|t| wanted(t.index) && !t.enabled) {
        api::set_trace(t.index, crate::model::TracePatch { enabled: Some(true), ..Default::default() }).await?;
    }
    for t in traces.iter().filter(|t| !wanted(t.index) && t.enabled) {
        api::set_trace(t.index, crate::model::TracePatch { enabled: Some(false), ..Default::default() }).await?;
    }
    Ok(())
}
async fn start_capture_impl(args: Args) -> Result<Value, PxError> {
    let p = &args.params;
    let plan = plan(p)?;
    // The device: opened when it is not the open one.
    if let Some(id) = str_arg(p, "deviceId").filter(|i| !i.is_empty()) {
        let known = api::devices().await?;
        let Some(device) = known.iter().find(|d| d.id == id) else {
            return Err(PxError::new(PxErrorCode::MissingDevice, format!("no device has the id {id}")));
        };
        if !device.active {
            api::open_device(id.to_string()).await?;
        }
    }
    require_device().await?;
    let mut warnings: Vec<String> = Vec::new();
    select_channels(&plan.digital, &plan.analog).await?;
    for (id, text) in &plan.presets {
        set_choice(id, text).await?;
    }
    if let Some(rate) = plan.sample_rate {
        api::set_sample_rate(rate).await?;
    }
    if let Some(volts) = plan.threshold_volts {
        set_number("vth", volts).await?;
    }
    if plan.rle {
        api::set_device_option("rle".into(), DeviceOptionValue { bool_value: Some(true), ..Default::default() }).await?;
    }
    if plan.manual {
        api::set_collect_mode(CollectMode::Single).await?;
    }
    if let Some(seconds) = plan.repeat_interval {
        api::set_repeat_interval(seconds).await?;
    }
    if let Some(ratio) = plan.capture_ratio {
        match option("capture_ratio").await {
            Ok(_) => set_number("capture_ratio", ratio as f64).await?,
            Err(_) => warnings.push("captureRatio was ignored: the device has no capture_ratio option".into()),
        }
    }
    if let Some(seconds) = plan.duration_s {
        let rate = api::sample_config().await?.sample_rate;
        api::set_sample_limit((seconds * rate).round().max(1.0) as u64).await?;
    } else if let Some(count) = plan.sample_count {
        api::set_sample_limit(count).await?;
    }
    api::start_capture(false).await?;
    let status = api::capture_status().await?;
    let config = api::sample_config().await?;
    Ok(json!({
        "started": true,
        "capture_id": status.captures,
        "state": state_code(status.state),
        "state_name": state_name(status.state),
        "sample_rate": config.sample_rate,
        "sample_limit": config.sample_limit,
        "warnings": warnings,
    }))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn params(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }
    #[test]
    fn an_empty_start_changes_nothing() {
        let p = plan(&params(json!({}))).unwrap();
        assert!(p.digital.is_empty() && p.sample_rate.is_none() && !p.manual && p.presets.is_empty());
    }
    #[test]
    fn the_configuration_is_read() {
        let p = plan(&params(json!({
            "logicDeviceConfiguration": {
                "digitalChannels": [0, 1], "digitalSampleRate": 1000000, "digitalThresholdVolts": 1.8,
                "rleEnabled": true, "thresholdPreset": "3.3V"
            },
            "captureConfiguration": {
                "manualCaptureMode": { "sampleCount": 5000 }, "captureRatio": 20, "repeatIntervalSeconds": 0.5
            }
        })))
        .unwrap();
        assert_eq!(p.digital, [0, 1]);
        assert_eq!((p.sample_rate, p.threshold_volts, p.rle), (Some(1_000_000), Some(1.8), true));
        assert_eq!(p.presets, [("threshold", "3.3V".to_string())]);
        assert_eq!((p.manual, p.sample_count, p.capture_ratio, p.repeat_interval), (true, Some(5000), Some(20), Some(0.5)));
    }
    #[test]
    fn what_pxtool_refuses_is_refused_before_anything_changes() {
        for (config, what) in [
            (json!({ "logicDeviceConfiguration": { "glitchFilters": [{ "channelIndex": 0, "threshold": 2 }] } }), "glitch"),
            (json!({ "logicDeviceConfiguration": { "diskCacheEnabled": true } }), "disk cache"),
            (json!({ "logicDeviceConfiguration": { "streamBufferSizeGB": 2 } }), "disk cache"),
            (json!({ "captureConfiguration": { "digitalCaptureMode": { "triggerChannelIndex": 0, "triggerType": "rising" } } }), "trigger"),
        ] {
            let e = plan(&params(config)).unwrap_err();
            assert_eq!(e.code, PxErrorCode::ConfigNotSupported, "{what}: {e:?}");
        }
        // A trigger block without a channel is PXTOOL's "no trigger".
        assert!(plan(&params(json!({ "captureConfiguration": { "digitalCaptureMode": {} } }))).is_ok());
    }
    #[test]
    fn values_out_of_range_are_invalid() {
        for config in [
            json!({ "logicDeviceConfiguration": { "digitalSampleRate": 0 } }),
            json!({ "logicDeviceConfiguration": { "digitalChannels": [0, "x"] } }),
            json!({ "captureConfiguration": { "captureRatio": 101 } }),
            json!({ "captureConfiguration": { "manualCaptureMode": { "sampleCount": 0 } } }),
            json!({ "captureConfiguration": { "timedCaptureMode": { "durationSeconds": -1 } } }),
            json!({ "captureConfiguration": { "repeatIntervalSeconds": -2 } }),
        ] {
            let e = plan(&params(config.clone())).unwrap_err();
            assert_eq!(e.code, PxErrorCode::InvalidRequest, "{config}: {e:?}");
        }
    }
}
