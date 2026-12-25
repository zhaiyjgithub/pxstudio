//! Devices and channels (design §6.1): `list_device_options`,
//! `set_device_option`, `open_device`, `get_channel_config`,
//! `set_channel_config`, `get_sample_config`, `set_sample_config`,
//! `set_collect_mode` and `set_demo_pattern`.
use futures_util::FutureExt;
use serde_json::{Value, json};
use crate::{
    api,
    error::{PxError, PxErrorCode},
    model::{ChannelConfigPatch, DeviceOption, DeviceOptionKind, DeviceOptionValue, TracePatch},
};
use super::{
    Args,
    shape::*,
    util::require_device,
};
pub fn tools() -> Vec<super::Tool> {
    vec![
        tool(
            "list_device_options",
            desc("List the open device's options (`device_options`: work-mode specific settings such as the input threshold, operation mode, filter, buffer, RLE) with their current `value`, kind (`bool`, `number`, `choice`), choices or range, and `locked`. Read only.", &[SESSION]),
            true,
            || object(json!({}), &[], true),
            |a| list_device_options(a).boxed(),
        ),
        tool(
            "set_device_option",
            desc("Set one device option by `id` (see list_device_options). `value` is a boolean for a bool option, a number for a number option, and a choice's id or label for a choice option. Returns the option as it reads back. The work mode is not an option: use set_sample_config.", &[SESSION]),
            true,
            || object(json!({ "id": string("The option id."), "value": { "type": ["boolean", "number", "string"], "description": "The new value." } }), &["id", "value"], true),
            |a| set_device_option(a).boxed(),
        ),
        tool(
            "open_device",
            desc("Open a device (from get_devices; the demo device included) in the active session. The device that was open is closed, and the session's capture data goes with it. Returns the open device and its sample configuration.", &[SESSION]),
            true,
            || object(json!({ "device_id": string("The device `id` from get_devices.") }), &["device_id"], true),
            |a| open_device(a).boxed(),
        ),
        tool(
            "get_channel_config",
            desc("Read the channels' configuration: name, enabled, colour and, for oscilloscope and analog channels, volts per division (`vdiv_mv`), offset, coupling, probe factor and the values each allows. `channel` selects one; otherwise all. Read only.", &[SESSION]),
            true,
            || object(json!({ "channel": int("A channel index.") }), &[], true),
            |a| get_channel_config(a).boxed(),
        ),
        tool(
            "set_channel_config",
            desc("Change one channel: `name`, `enabled`, `color` (any channel) and `vdiv_mv`, `offset`, `coupling` (dc, ac, gnd), `factor` (oscilloscope and analog channels). Unlisted settings stay. Returns the channel as it reads back.", &[SESSION]),
            true,
            || {
                object(
                    json!({
                        "channel": int("The channel index."),
                        "name": string("The channel's name."),
                        "enabled": boolean("Whether the channel captures."),
                        "color": string("The trace colour, e.g. #ff0000."),
                        "vdiv_mv": number("Millivolts per division (one of `vdivs_mv`)."),
                        "offset": int("Vertical offset in the device's steps."),
                        "coupling": choice(&names(&COUPLINGS), "Input coupling."),
                        "factor": number("Probe factor (one of `factors`)."),
                    }),
                    &["channel"],
                    true,
                )
            },
            |a| set_channel_config(a).boxed(),
        ),
        tool(
            "get_sample_config",
            desc("Read the sample configuration: sample rate and limit with the values the device allows, timebase, work mode (logic, analog, dso) and the modes it has, collect mode (single, repeat, loop), repeat interval, demo pattern. Read only.", &[SESSION]),
            true,
            || object(json!({}), &[], true),
            |a| get_sample_config(a).boxed(),
        ),
        tool(
            "set_sample_config",
            desc("Change the work mode (`work_mode`: logic, analog, dso), the sample rate (`sample_rate_hz`), the number of samples to capture (`sample_limit`) and the oscilloscope timebase (`timebase_ns`); in that order. Changing the work mode changes the channels and may reset the rate and limit. Returns the sample configuration as it reads back.", &[SESSION]),
            true,
            || {
                object(
                    json!({
                        "work_mode": choice(&names(&WORK_MODES), "The work mode."),
                        "sample_rate_hz": json!({ "type": "integer", "minimum": 1, "description": "Samples per second (one of `sample_rates_hz`)." }),
                        "sample_limit": json!({ "type": "integer", "minimum": 1, "description": "Samples to capture (one of `sample_depths`)." }),
                        "timebase_ns": json!({ "type": "integer", "minimum": 1, "description": "Oscilloscope time per division, in nanoseconds." }),
                    }),
                    &[],
                    true,
                )
            },
            |a| set_sample_config(a).boxed(),
        ),
        tool(
            "set_collect_mode",
            desc("Set the collect mode (`single`, `repeat`, `loop`) and, for repeat, the interval between captures. Returns the sample configuration as it reads back. The demo device loops only with its random pattern.", &[SESSION]),
            true,
            || {
                object(
                    json!({
                        "mode": choice(&names(&COLLECT_MODES), "The collect mode."),
                        "repeat_interval_s": json!({ "type": "number", "minimum": 0, "description": "Seconds between captures in repeat mode." }),
                    }),
                    &[],
                    true,
                )
            },
            |a| set_collect_mode(a).boxed(),
        ),
        tool(
            "set_demo_pattern",
            desc("Choose what the demo device generates (`pattern`, one of `demo_patterns` of get_sample_config, e.g. `protocol` or `random`). Demo device only.", &[SESSION]),
            true,
            || object(json!({ "pattern": string("The pattern name.") }), &["pattern"], true),
            |a| set_demo_pattern(a).boxed(),
        ),
    ]
}
async fn option(id: &str) -> Result<DeviceOption, PxError> {
    api::device_options()
        .await?
        .into_iter()
        .find(|o| o.id == id)
        .ok_or_else(|| PxError::new(PxErrorCode::ConfigNotSupported, format!("the device has no `{id}` option")))
}
async fn list_device_options(_: Args) -> Result<Value, PxError> {
    require_device().await?;
    let list: Vec<Value> = api::device_options().await?.iter().map(device_option).collect();
    Ok(json!({ "count": list.len(), "options": list }))
}
async fn set_device_option(args: Args) -> Result<Value, PxError> {
    let p = &args.params;
    let id = req_str(p, "id")?;
    require_device().await?;
    let o = option(id).await?;
    let value = &p["value"];
    let mismatch = |want: &str| PxError::invalid(format!("/value: option `{id}` takes {want}"));
    let new = match o.kind {
        DeviceOptionKind::Bool => DeviceOptionValue { bool_value: Some(value.as_bool().ok_or_else(|| mismatch("a boolean"))?), ..Default::default() },
        DeviceOptionKind::Number => DeviceOptionValue { number_value: Some(value.as_f64().ok_or_else(|| mismatch("a number"))?), ..Default::default() },
        DeviceOptionKind::Choice => {
            let wanted = value.as_str().ok_or_else(|| mismatch("a choice id"))?;
            let hit = o
                .choices
                .iter()
                .find(|c| c.id == wanted)
                .or_else(|| o.choices.iter().find(|c| c.id.eq_ignore_ascii_case(wanted) || c.label.eq_ignore_ascii_case(wanted)));
            let Some(choice) = hit else {
                let all: Vec<&str> = o.choices.iter().map(|c| c.id.as_str()).collect();
                return Err(PxError::new(PxErrorCode::ConfigInvalid, format!("`{id}` takes one of {}, not `{wanted}`", all.join(", "))));
            };
            DeviceOptionValue { choice_value: Some(choice.id.clone()), ..Default::default() }
        }
    };
    api::set_device_option(id.to_string(), new).await?;
    Ok(json!({ "option": device_option(&option(id).await?) }))
}
async fn open_device(args: Args) -> Result<Value, PxError> {
    let id = req_str(&args.params, "device_id")?;
    if !api::devices().await?.iter().any(|d| d.id == id) {
        return Err(PxError::new(PxErrorCode::MissingDevice, format!("no device has the id {id}")));
    }
    api::open_device(id.to_string()).await?;
    let device = require_device().await?;
    Ok(json!({ "device": current_device(&device), "sample_config": sample_config(&api::sample_config().await?) }))
}
async fn channels_json(only: Option<i32>) -> Result<Vec<Value>, PxError> {
    let traces = api::traces().await?;
    let configs = api::channel_configs().await?;
    if let Some(i) = only {
        if !traces.iter().any(|t| t.index == i) {
            return Err(PxError::new(PxErrorCode::ChannelNotFound, format!("no channel {i}")));
        }
    }
    Ok(traces
        .iter()
        .filter(|t| only.is_none_or(|i| i == t.index))
        .map(|t| channel(t, configs.iter().find(|c| c.index == t.index)))
        .collect())
}
async fn get_channel_config(args: Args) -> Result<Value, PxError> {
    require_device().await?;
    let list = channels_json(opt_i32(&args.params, "channel")?).await?;
    Ok(json!({ "count": list.len(), "channels": list }))
}
async fn set_channel_config(args: Args) -> Result<Value, PxError> {
    let p = &args.params;
    let index = opt_i32(p, "channel")?.ok_or_else(|| PxError::invalid("missing channel"))?;
    require_one_of(p, &["name", "enabled", "color", "vdiv_mv", "offset", "coupling", "factor"])?;
    require_device().await?;
    let coupling = pick_opt(p, "coupling", &COUPLINGS)?;
    channels_json(Some(index)).await?;
    let trace = TracePatch { name: opt_str(p, "name").map(str::to_string), enabled: opt_bool(p, "enabled"), color: opt_str(p, "color").map(str::to_string) };
    if trace != TracePatch::default() {
        api::set_trace(index, trace).await?;
    }
    let config = ChannelConfigPatch { vdiv_mv: opt_f64(p, "vdiv_mv"), offset: opt_f64(p, "offset"), coupling, factor: opt_f64(p, "factor") };
    if config != ChannelConfigPatch::default() {
        api::set_channel_config(index, config).await?;
    }
    let channel = channels_json(Some(index)).await?.remove(0);
    Ok(json!({ "channel": channel }))
}
async fn get_sample_config(_: Args) -> Result<Value, PxError> {
    require_device().await?;
    Ok(sample_config(&api::sample_config().await?))
}
async fn set_sample_config(args: Args) -> Result<Value, PxError> {
    let p = &args.params;
    require_one_of(p, &["work_mode", "sample_rate_hz", "sample_limit", "timebase_ns"])?;
    let mode = pick_opt(p, "work_mode", &WORK_MODES)?;
    let (rate, limit, timebase) = (opt_u64(p, "sample_rate_hz")?, opt_u64(p, "sample_limit")?, opt_u64(p, "timebase_ns")?);
    require_device().await?;
    if let Some(mode) = mode {
        api::set_work_mode(mode).await?;
    }
    if let Some(rate) = rate {
        api::set_sample_rate(rate).await?;
    }
    if let Some(limit) = limit {
        api::set_sample_limit(limit).await?;
    }
    if let Some(ns) = timebase {
        api::set_timebase(ns).await?;
    }
    Ok(sample_config(&api::sample_config().await?))
}
async fn set_collect_mode(args: Args) -> Result<Value, PxError> {
    let p = &args.params;
    require_one_of(p, &["mode", "repeat_interval_s"])?;
    let mode = pick_opt(p, "mode", &COLLECT_MODES)?;
    require_device().await?;
    if let Some(mode) = mode {
        api::set_collect_mode(mode).await?;
    }
    if let Some(s) = opt_f64(p, "repeat_interval_s") {
        api::set_repeat_interval(s).await?;
    }
    Ok(sample_config(&api::sample_config().await?))
}
async fn set_demo_pattern(args: Args) -> Result<Value, PxError> {
    let pattern = req_str(&args.params, "pattern")?;
    require_device().await?;
    let config = api::sample_config().await?;
    if !config.patterns.is_empty() && !config.patterns.iter().any(|p| p == pattern) {
        return Err(PxError::invalid(format!("/pattern: expected one of {}, not `{pattern}`", config.patterns.join(", "))));
    }
    api::set_demo_pattern(pattern.to_string()).await?;
    let config = api::sample_config().await?;
    Ok(json!({ "demo_pattern": config.pattern, "demo_patterns": config.patterns }))
}


