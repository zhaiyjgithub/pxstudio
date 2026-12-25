//! Trigger and glitch filter (design §6.2): `get_trigger`,
//! `set_logic_trigger`, `set_dso_trigger`, `get_glitch_filter`,
//! `apply_glitch_filter` and `clear_glitch_filter`.
use futures_util::FutureExt;
use serde_json::{Map, Value, json};
use crate::{
    api,
    error::PxError,
    model::{GlitchChannel, TriggerStage},
};
use super::{
    Args,
    shape::*,
    util::require_device,
};
pub fn tools() -> Vec<super::Tool> {
    vec![
        tool(
            "get_trigger",
            desc("Read the trigger: what the device allows (`capabilities`: logic, oscilloscope, advanced, stages, position range) and the logic and oscilloscope trigger settings. Read only.", &[SESSION]),
            true,
            || object(json!({}), &[], true),
            |a| get_trigger(a).boxed(),
        ),
        tool(
            "set_logic_trigger",
            desc("Change the logic trigger; only the fields you pass change. `simple` is one condition per channel, channel 0 first, from `0` (low), `1` (high), `X` (any), `R` (rising), `F` (falling), `C` (either edge). `stages` (advanced mode) replaces all stages. The demo device has no advanced or serial trigger (`configNotSupported`). A capture started afterwards uses it. Returns the trigger as it reads back.", &[SESSION]),
            true,
            schema_logic,
            |a| set_logic_trigger(a).boxed(),
        ),
        tool(
            "set_dso_trigger",
            desc("Change the oscilloscope trigger; only the fields you pass change. Works in the dso work mode (set_sample_config). Returns the trigger as it reads back.", &[SESSION]),
            true,
            || {
                object(
                    json!({
                        "position": json!({ "type": "integer", "minimum": 0, "maximum": 99, "description": "Trigger position in percent of the capture." }),
                        "source": choice(&names(&DSO_SOURCES), "What triggers."),
                        "slope": choice(&names(&DSO_SLOPES), "Which edge triggers."),
                        "channel": json!({ "type": "integer", "minimum": 0, "maximum": 1, "description": "The trigger channel." }),
                        "margin": json!({ "type": "integer", "minimum": 0, "maximum": 15, "description": "Trigger sensitivity margin." }),
                        "holdoff_ns": json!({ "type": "number", "minimum": 0, "description": "Hold-off time in nanoseconds." }),
                        "level": number("Trigger level in millivolts, within `level_min` to `level_max` of get_trigger."),
                    }),
                    &[],
                    true,
                )
            },
            |a| set_dso_trigger(a).boxed(),
        ),
        tool(
            "get_glitch_filter",
            desc("Read the glitch filter: the per-channel settings, whether a filter is applied to the captured data, the regions it changed, and `block` (why it cannot be applied now: noData, capturing, loop, notLogic). Read only.", &[SESSION]),
            true,
            || object(json!({}), &[], true),
            |a| get_glitch_filter(a).boxed(),
        ),
        tool(
            "apply_glitch_filter",
            desc("Apply the glitch filter to the captured data of logic channels: pulses up to `threshold` samples wide are removed (`enabled`) and/or the signal is inverted (`invert`). Replaces the filter that was applied, rewrites the captured data in place (clear_glitch_filter restores it) and is dropped by the next capture. Needs captured data, no capture running. Returns the filter state and the regions changed.", &[SESSION]),
            true,
            || {
                object(
                    json!({ "channels": { "type": "array", "description": "The channels to filter.", "items": {
                        "type": "object", "required": ["index"], "properties": {
                            "index": int("The logic channel."),
                            "enabled": boolean("Remove glitches (default true)."),
                            "invert": boolean("Invert the signal (default false)."),
                            "threshold": json!({ "type": "integer", "minimum": 1, "description": "Pulses at most this many samples wide are removed (default 3)." }),
                            "mode": choice(&names(&GLITCH_MODES), "Which pulses are removed (default both)."),
                        } } } }),
                    &["channels"],
                    true,
                )
            },
            |a| apply_glitch_filter(a).boxed(),
        ),
        tool(
            "clear_glitch_filter",
            desc("Take the glitch filter out of the captured data and reset its settings. Returns the filter state.", &[SESSION]),
            true,
            || object(json!({}), &[], true),
            |a| clear_glitch_filter(a).boxed(),
        ),
    ]
}
fn schema_logic() -> Value {
    let stage = json!({
        "type": "object",
        "properties": {
            "value0": string("Condition per channel, as `simple`."),
            "value1": string("Second condition per channel."),
            "inv0": boolean("Invert value0."),
            "inv1": boolean("Invert value1."),
            "logic": choice(&names(&TRIGGER_LOGICS), "How value0 and value1 combine."),
            "contiguous": boolean("The matches must be consecutive."),
            "count": json!({ "type": "integer", "minimum": 1, "description": "Matches needed." }),
        },
    });
    object(
        json!({
            "enabled": boolean("Whether the capture waits for the trigger."),
            "position": json!({ "type": "integer", "minimum": 0, "description": "Trigger position in percent of the capture." }),
            "mode": choice(&names(&TRIGGER_MODES), "The trigger mode."),
            "simple": string("Simple trigger: one condition per channel."),
            "stages": { "type": "array", "items": stage, "description": "Advanced trigger stages." },
            "serial": { "type": "object", "description": "Serial trigger.", "properties": {
                "start": string("Start condition."), "stop": string("Stop condition."), "clock": string("Clock condition."),
                "data_channel": int("The data channel."), "data": string("The data pattern."),
                "bits": json!({ "type": "integer", "minimum": 0, "description": "Bits to match." }) } },
        }),
        &[],
        true,
    )
}
async fn get_trigger(_: Args) -> Result<Value, PxError> {
    require_device().await?;
    Ok(trigger_state(&api::trigger_state().await?))
}
fn stage_from(o: &Map<String, Value>, width: usize, base: &TriggerStage) -> Result<TriggerStage, PxError> {
    let blank = "X".repeat(width);
    Ok(TriggerStage {
        value0: opt_str(o, "value0").map(str::to_string).unwrap_or_else(|| if base.value0.is_empty() { blank.clone() } else { base.value0.clone() }),
        value1: opt_str(o, "value1").map(str::to_string).unwrap_or_else(|| if base.value1.is_empty() { blank.clone() } else { base.value1.clone() }),
        inv0: opt_bool(o, "inv0").unwrap_or(base.inv0),
        inv1: opt_bool(o, "inv1").unwrap_or(base.inv1),
        logic: pick_opt(o, "logic", &TRIGGER_LOGICS)?.unwrap_or(base.logic),
        contiguous: opt_bool(o, "contiguous").unwrap_or(base.contiguous),
        count: opt_u32(o, "count")?.unwrap_or(1),
    })
}
async fn set_logic_trigger(args: Args) -> Result<Value, PxError> {
    let p = &args.params;
    require_one_of(p, &["enabled", "position", "mode", "simple", "stages", "serial"])?;
    require_device().await?;
    let state = api::trigger_state().await?;
    let mut t = state.logic.clone();
    let width = state.capabilities.channels as usize;
    if let Some(v) = opt_bool(p, "enabled") {
        t.enabled = v;
    }
    if let Some(v) = opt_u32(p, "position")? {
        t.position = v;
    }
    if let Some(v) = pick_opt(p, "mode", &TRIGGER_MODES)? {
        t.mode = v;
    }
    if let Some(v) = opt_str(p, "simple") {
        t.simple = v.to_string();
    }
    if let Some(Value::Array(list)) = p.get("stages") {
        let blank = TriggerStage::default();
        t.stages = list
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let o = s.as_object().ok_or_else(|| PxError::invalid(format!("/stages/{i}: expected object")))?;
                stage_from(o, width, state.logic.stages.get(i).unwrap_or(&blank))
            })
            .collect::<Result<_, _>>()?;
    }
    if let Some(Value::Object(s)) = p.get("serial") {
        let serial = &mut t.serial;
        if let Some(v) = opt_str(s, "start") {
            serial.start = v.to_string();
        }
        if let Some(v) = opt_str(s, "stop") {
            serial.stop = v.to_string();
        }
        if let Some(v) = opt_str(s, "clock") {
            serial.clock = v.to_string();
        }
        if let Some(v) = opt_str(s, "data") {
            serial.data = v.to_string();
        }
        if let Some(v) = opt_i32(s, "data_channel")? {
            serial.data_channel = v;
        }
        if let Some(v) = opt_u32(s, "bits")? {
            serial.bits = v;
        }
    }
    api::set_logic_trigger(t).await?;
    Ok(json!({ "logic": logic_trigger(&api::trigger_state().await?.logic) }))
}
async fn set_dso_trigger(args: Args) -> Result<Value, PxError> {
    let p = &args.params;
    require_one_of(p, &["position", "source", "slope", "channel", "margin", "holdoff_ns", "level"])?;
    require_device().await?;
    let mut t = api::trigger_state().await?.dso;
    if let Some(v) = opt_u32(p, "position")? {
        t.position = v;
    }
    if let Some(v) = pick_opt(p, "source", &DSO_SOURCES)? {
        t.source = v;
    }
    if let Some(v) = pick_opt(p, "slope", &DSO_SLOPES)? {
        t.slope = v;
    }
    if let Some(v) = opt_u32(p, "channel")? {
        t.channel = v;
    }
    if let Some(v) = opt_u32(p, "margin")? {
        t.margin = v;
    }
    if let Some(v) = opt_f64(p, "holdoff_ns") {
        t.holdoff_ns = v;
    }
    if let Some(v) = opt_f64(p, "level") {
        t.level = v;
    }
    api::set_dso_trigger(t).await?;
    Ok(json!({ "dso": dso_trigger(&api::trigger_state().await?.dso) }))
}
async fn get_glitch_filter(_: Args) -> Result<Value, PxError> {
    require_device().await?;
    Ok(glitch_state(&api::glitch_state().await?))
}
async fn apply_glitch_filter(args: Args) -> Result<Value, PxError> {
    let Some(Value::Array(list)) = args.params.get("channels") else {
        return Err(PxError::invalid("missing channels"));
    };
    require_device().await?;
    let current = api::glitch_state().await?;
    let mut rows = Vec::new();
    for (i, item) in list.iter().enumerate() {
        let o = item.as_object().ok_or_else(|| PxError::invalid(format!("/channels/{i}: expected object")))?;
        let index = opt_i32(o, "index")?.ok_or_else(|| PxError::invalid(format!("/channels/{i}: missing index")))?;
        let base = current.channels.iter().find(|c| c.index == index).cloned().unwrap_or(GlitchChannel { index, threshold: 3, ..Default::default() });
        rows.push(GlitchChannel {
            index,
            enabled: opt_bool(o, "enabled").unwrap_or(true),
            invert: opt_bool(o, "invert").unwrap_or(false),
            threshold: opt_u32(o, "threshold")?.unwrap_or(if base.threshold == 0 { 3 } else { base.threshold }),
            mode: pick_opt(o, "mode", &GLITCH_MODES)?.unwrap_or(base.mode),
        });
    }
    let regions = api::glitch_apply(rows).await?;
    let mut v = glitch_state(&api::glitch_state().await?);
    v["regions_changed"] = num(regions);
    Ok(v)
}
async fn clear_glitch_filter(_: Args) -> Result<Value, PxError> {
    require_device().await?;
    api::glitch_clear().await?;
    Ok(glitch_state(&api::glitch_state().await?))
}
