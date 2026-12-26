//! What the tools of the PXStudio groups (`device`, `trigger`, `sessions`,
//! `view`, `decode`) share: the JSON form of the model types (they are
//! `JsObject`s, not serde types), enum names, argument readers, schema and
//! description helpers.
use std::fmt::Debug;
use futures_util::future::BoxFuture;
use serde_json::{Map, Value, json};
use crate::{
    error::PxError,
    model::*,
};
use super::{Args, Tool};
pub type Handler = BoxFuture<'static, Result<Value, PxError>>;
// ---- descriptions and schemas ----
/// Added to the description of every tool that runs in a session.
pub const SESSION: &str = " Side effect: with the optional argument `session_id` set to a session that is not the active one, PXStudio makes that session the active one first, as a click on its tab does, which stops the capture of the session that was active.";
/// Added to the description of every tool that writes a file.
pub const OVERWRITE: &str = " The path must be absolute and its parent folder must exist. An existing file is an error unless `overwrite` is true.";
/// A description with its notes, kept for the life of the program.
pub fn desc(text: &str, notes: &[&str]) -> &'static str {
    let mut s = text.to_string();
    for n in notes {
        s.push_str(n);
    }
    Box::leak(s.into_boxed_str())
}
/// A tool of the PXStudio groups.
pub fn tool(
    name: &'static str,
    description: &'static str,
    session: bool,
    schema: fn() -> Value,
    handler: fn(Args) -> Handler,
) -> Tool {
    Tool { name, description, schema, session, handler }
}
/// An object schema; `session` adds the optional `session_id`.
pub fn object(properties: Value, required: &[&str], session: bool) -> Value {
    let mut properties = match properties {
        Value::Object(o) => o,
        _ => Map::new(),
    };
    if session {
        properties.insert("session_id".into(), json!({ "type": "integer", "description": "The session to run in; default: the active session." }));
    }
    json!({ "type": "object", "properties": properties, "required": required })
}
pub fn int(description: &str) -> Value {
    json!({ "type": "integer", "description": description })
}
pub fn nonneg(description: &str) -> Value {
    json!({ "type": "integer", "minimum": 0, "description": description })
}
pub fn number(description: &str) -> Value {
    json!({ "type": "number", "description": description })
}
pub fn string(description: &str) -> Value {
    json!({ "type": "string", "description": description })
}
pub fn boolean(description: &str) -> Value {
    json!({ "type": "boolean", "description": description })
}
pub fn choice<S: AsRef<str>>(names: &[S], description: &str) -> Value {
    let names: Vec<&str> = names.iter().map(AsRef::as_ref).collect();
    json!({ "type": "string", "enum": names, "description": description })
}
// ---- arguments ----
pub fn req_str<'a>(p: &'a Map<String, Value>, key: &str) -> Result<&'a str, PxError> {
    p.get(key).and_then(Value::as_str).ok_or_else(|| PxError::invalid(format!("missing {key}")))
}
pub fn req_int(p: &Map<String, Value>, key: &str) -> Result<i64, PxError> {
    p.get(key).and_then(super::util::as_int).ok_or_else(|| PxError::invalid(format!("missing {key}")))
}
pub fn req_f64(p: &Map<String, Value>, key: &str) -> Result<f64, PxError> {
    p.get(key).and_then(Value::as_f64).ok_or_else(|| PxError::invalid(format!("missing {key}")))
}
pub fn opt_int(p: &Map<String, Value>, key: &str) -> Result<Option<i64>, PxError> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => super::util::as_int(v).map(Some).ok_or_else(|| PxError::invalid(format!("/{key}: expected integer"))),
    }
}
pub fn opt_i32(p: &Map<String, Value>, key: &str) -> Result<Option<i32>, PxError> {
    opt_int(p, key)?
        .map(|v| i32::try_from(v).map_err(|_| PxError::invalid(format!("/{key}: out of range"))))
        .transpose()
}
pub fn opt_u32(p: &Map<String, Value>, key: &str) -> Result<Option<u32>, PxError> {
    opt_int(p, key)?
        .map(|v| u32::try_from(v).map_err(|_| PxError::invalid(format!("/{key}: out of range"))))
        .transpose()
}
pub fn req_u64(p: &Map<String, Value>, key: &str) -> Result<u64, PxError> {
    u64::try_from(req_int(p, key)?).map_err(|_| PxError::invalid(format!("/{key}: must be 0 or more")))
}
pub fn opt_u64(p: &Map<String, Value>, key: &str) -> Result<Option<u64>, PxError> {
    opt_int(p, key)?
        .map(|v| u64::try_from(v).map_err(|_| PxError::invalid(format!("/{key}: must be 0 or more"))))
        .transpose()
}
pub fn opt_f64(p: &Map<String, Value>, key: &str) -> Option<f64> {
    p.get(key).and_then(Value::as_f64)
}
pub fn opt_bool(p: &Map<String, Value>, key: &str) -> Option<bool> {
    p.get(key).and_then(Value::as_bool)
}
pub fn opt_str<'a>(p: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    p.get(key).and_then(Value::as_str)
}
/// A list of integers (absent: `None`).
pub fn opt_ints(p: &Map<String, Value>, key: &str) -> Result<Option<Vec<i32>>, PxError> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(_)) => super::util::int_list(p, key).map(Some),
        Some(_) => Err(PxError::invalid(format!("/{key}: expected array"))),
    }
}
pub fn require_one_of(p: &Map<String, Value>, keys: &[&str]) -> Result<(), PxError> {
    if keys.iter().any(|k| p.contains_key(*k)) {
        Ok(())
    } else {
        Err(PxError::invalid(format!("pass at least one of {}", keys.join(", "))))
    }
}
// ---- names ----
/// `PositiveDuty` as `positive_duty`.
pub fn name<T: Debug>(v: &T) -> String {
    let s = format!("{v:?}");
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}
fn key(s: &str) -> String {
    s.chars().filter(|c| *c != '_' && *c != '-').map(|c| c.to_ascii_lowercase()).collect()
}
/// The member of `all` that `wanted` names (any case, `_` and `-` ignored).
pub fn pick<T: Copy + Debug>(all: &[T], wanted: &str, what: &str) -> Result<T, PxError> {
    all.iter().copied().find(|v| key(&format!("{v:?}")) == key(wanted)).ok_or_else(|| {
        let names: Vec<String> = all.iter().map(name).collect();
        PxError::invalid(format!("/{what}: expected one of {}, not `{wanted}`", names.join(", ")))
    })
}
pub fn pick_opt<T: Copy + Debug>(p: &Map<String, Value>, key: &str, all: &[T]) -> Result<Option<T>, PxError> {
    opt_str(p, key).map(|s| pick(all, s, key)).transpose()
}
pub const WORK_MODES: [WorkMode; 3] = [WorkMode::Logic, WorkMode::Analog, WorkMode::Dso];
pub const COLLECT_MODES: [CollectMode; 3] = [CollectMode::Single, CollectMode::Repeat, CollectMode::Loop];
pub const COUPLINGS: [Coupling; 3] = [Coupling::Dc, Coupling::Ac, Coupling::Gnd];
pub const TRIGGER_MODES: [TriggerMode; 3] = [TriggerMode::Simple, TriggerMode::Advanced, TriggerMode::Serial];
pub const TRIGGER_LOGICS: [TriggerLogic; 2] = [TriggerLogic::Or, TriggerLogic::And];
pub const DSO_SOURCES: [DsoTriggerSource; 5] =
    [DsoTriggerSource::Auto, DsoTriggerSource::Ch0, DsoTriggerSource::Ch1, DsoTriggerSource::Ch0AndCh1, DsoTriggerSource::Ch0OrCh1];
pub const DSO_SLOPES: [DsoTriggerSlope; 2] = [DsoTriggerSlope::Rising, DsoTriggerSlope::Falling];
pub const GLITCH_MODES: [GlitchMode; 3] = [GlitchMode::Both, GlitchMode::High, GlitchMode::Low];
pub const MATH_OPS: [MathOp; 4] = [MathOp::Add, MathOp::Sub, MathOp::Mul, MathOp::Div];
pub const FFT_WINDOWS: [FftWindow; 5] = [FftWindow::Rectangle, FftWindow::Hann, FftWindow::Hamming, FftWindow::Blackman, FftWindow::FlatTop];
pub const FFT_Y_MODES: [FftYMode; 2] = [FftYMode::Linear, FftYMode::Dbv];
pub const PROTOCOL_FORMATS: [ProtocolExportFormat; 2] = [ProtocolExportFormat::Csv, ProtocolExportFormat::Txt];
pub fn names<T: Debug>(all: &[T]) -> Vec<String> {
    all.iter().map(name).collect()
}
// ---- model to JSON ----
/// A whole number as an integer, else a float (the model keeps sample
/// counts in `f64`).
pub fn num(v: f64) -> Value {
    if v.is_finite() && v.fract() == 0.0 && v.abs() < 9.0e15 {
        json!(v as i64)
    } else {
        json!(v)
    }
}
pub fn nums(v: &[f64]) -> Vec<Value> {
    v.iter().map(|x| num(*x)).collect()
}
/// The time of `sample` in seconds at `rate` hertz (null without a rate).
pub fn time_s(sample: f64, rate: f64) -> Value {
    if rate > 0.0 { json!(sample / rate) } else { Value::Null }
}
pub fn device_option(o: &DeviceOption) -> Value {
    let value = match o.kind {
        DeviceOptionKind::Bool => json!(o.bool_value),
        DeviceOptionKind::Number => json!(o.number_value),
        DeviceOptionKind::Choice => json!(o.choice_value),
    };
    let mut v = json!({
        "id": o.id, "label": o.label, "kind": name(&o.kind), "value": value, "locked": o.locked,
    });
    match o.kind {
        DeviceOptionKind::Choice => {
            v["choices"] = json!(o.choices.iter().map(|c| json!({ "id": c.id, "label": c.label })).collect::<Vec<_>>());
        }
        DeviceOptionKind::Number => {
            v["min"] = json!(o.min);
            v["max"] = json!(o.max);
            v["step"] = json!(o.step);
            v["decimals"] = json!(o.decimals);
            v["unit"] = json!(o.unit);
        }
        DeviceOptionKind::Bool => {}
    }
    v
}
pub fn current_device(d: &CurrentDevice) -> Value {
    json!({
        "id": d.id, "name": d.name, "driver_name": d.driver, "path": d.path, "is_demo": d.is_demo,
        "is_file": d.is_file, "is_hardware": d.is_hardware, "work_mode": name(&d.work_mode),
    })
}
pub fn sample_config(s: &SampleConfig) -> Value {
    json!({
        "sample_rate_hz": num(s.sample_rate), "sample_limit": num(s.sample_limit),
        "sample_rates_hz": nums(&s.sample_rates), "sample_depths": nums(&s.sample_depths),
        "hardware_depth": num(s.hardware_depth), "timebase_ns": num(s.timebase_ns), "timebases_ns": nums(&s.timebases),
        "work_mode": name(&s.work_mode), "work_modes": s.work_modes.iter().map(name).collect::<Vec<_>>(),
        "collect_mode": name(&s.collect_mode), "repeat_interval_s": s.repeat_interval, "repeat_fixed": s.repeat_fixed,
        "demo_pattern": s.pattern, "demo_patterns": s.patterns,
    })
}
/// A channel: its trace (name, enabled, colour) and, for an oscilloscope or
/// analog channel, its vertical settings.
pub fn channel(t: &TraceInfo, c: Option<&ChannelConfig>) -> Value {
    let mut v = json!({
        "index": t.index, "name": t.name, "base_name": t.base_name, "custom": t.custom, "type": name(&t.kind), "enabled": t.enabled, "color": t.color,
    });
    if let Some(c) = c {
        v["vdiv_mv"] = num(c.vdiv_mv);
        v["vdivs_mv"] = json!(nums(&c.vdivs_mv));
        v["offset"] = num(c.offset);
        v["offset_min"] = num(c.offset_min);
        v["offset_max"] = num(c.offset_max);
        v["coupling"] = json!(name(&c.coupling));
        v["couplings"] = json!(c.couplings.iter().map(name).collect::<Vec<_>>());
        v["factor"] = num(c.factor);
        v["factors"] = json!(nums(&c.factors));
        v["auto_set"] = json!(c.auto_set);
    }
    v
}
pub fn logic_trigger(t: &LogicTrigger) -> Value {
    json!({
        "enabled": t.enabled, "position": t.position, "mode": name(&t.mode), "simple": t.simple,
        "stages": t.stages.iter().map(stage).collect::<Vec<_>>(),
        "serial": { "start": t.serial.start, "stop": t.serial.stop, "clock": t.serial.clock,
                    "data_channel": t.serial.data_channel, "data": t.serial.data, "bits": t.serial.bits },
    })
}
pub fn stage(s: &TriggerStage) -> Value {
    json!({
        "value0": s.value0, "value1": s.value1, "inv0": s.inv0, "inv1": s.inv1,
        "logic": name(&s.logic), "contiguous": s.contiguous, "count": s.count,
    })
}
pub fn dso_trigger(t: &DsoTrigger) -> Value {
    json!({
        "position": t.position, "source": name(&t.source), "slope": name(&t.slope), "channel": t.channel,
        "margin": t.margin, "holdoff_ns": t.holdoff_ns, "level": t.level, "level_min": t.level_min, "level_max": t.level_max,
    })
}
pub fn trigger_state(t: &TriggerState) -> Value {
    let c = &t.capabilities;
    json!({
        "capabilities": {
            "present": c.present, "editable": c.editable, "logic": c.logic, "dso": c.dso, "advanced": c.advanced,
            "stream": c.stream, "channels": c.channels, "max_stages": c.max_stages, "min_position": c.min_position,
            "max_position": c.max_position, "dso_fields": c.dso_fields,
        },
        "logic": logic_trigger(&t.logic),
        "dso": dso_trigger(&t.dso),
    })
}
pub fn glitch_state(g: &GlitchFilterState) -> Value {
    json!({
        "applied": g.applied, "regions": num(g.regions), "block": name(&g.block),
        "channels": g.channels.iter().map(|c| json!({
            "index": c.index, "enabled": c.enabled, "invert": c.invert, "threshold": c.threshold, "mode": name(&c.mode),
        })).collect::<Vec<_>>(),
    })
}
pub fn session(s: &SessionInfo) -> Value {
    json!({
        "session_id": s.id, "title": s.title, "kind": s.kind, "device_name": s.device_name, "path": s.path,
        "active": s.active, "running": s.running, "have_data": s.have_data,
    })
}
pub fn decoder_load(d: &DecoderLoadResult) -> Value {
    json!({
        "saved_id": d.saved_id, "decoder_id": d.resolved_id, "analyzerId": d.instance_id,
        "missing_channels": d.missing_channels, "error": d.error,
    })
}
pub fn config_load(r: &ConfigLoadResult) -> Value {
    json!({
        "applied": r.applied,
        "skipped": r.skipped.iter().map(|s| json!({ "section": s.section, "reason": s.reason })).collect::<Vec<_>>(),
        "decoders": r.decoders.iter().map(decoder_load).collect::<Vec<_>>(),
    })
}
pub fn view(v: &ViewState, rate: f64) -> Value {
    json!({
        "width_px": num(v.width), "scale_s_per_px": v.scale, "offset_px": num(v.offset),
        "samples_per_pixel": v.samples_per_pixel, "offset_samples": num(v.offset_samples), "max_scale": v.max_scale,
        "sample_rate_hz": num(rate),
        "trigger_sample": v.trigger_sample.map(num),
        "cursors": v.cursors.iter().map(|c| json!({ "key": num(c.key), "sample": num(c.sample), "time_s": time_s(c.sample, rate) })).collect::<Vec<_>>(),
        "y_cursors": v.y_cursors.iter().map(|c| json!({ "key": num(c.key), "channel": c.channel, "volts": c.volts })).collect::<Vec<_>>(),
        "measure_point": v.measure_point.as_ref().map(|m| json!({ "channel": m.channel, "sample": num(m.sample), "time_s": time_s(m.sample, rate) })),
    })
}
pub fn decoder(d: &DecoderState) -> Value {
    json!({
        "analyzerId": d.instance_id, "decoder_id": d.decoder_id, "name": d.name, "running": d.running, "progress": d.progress,
        "error": d.error, "out_of_memory": d.out_of_memory, "missing_channels": d.missing_channels,
        "channels": d.channels, "options": d.options,
        "rows": d.rows.iter().map(|r| json!({ "index": r.index, "title": r.title, "count": num(r.count) })).collect::<Vec<_>>(),
        "stack": d.stack.iter().enumerate().map(|(i, s)| json!({ "index": i, "decoder_id": s.decoder_id, "name": s.name, "options": s.options, "shown": s.shown })).collect::<Vec<_>>(),
        "range": d.range.as_ref().map(|r| json!({ "start_sample": num(r.start), "end_sample": num(r.end) })),
        "format": d.format, "numeric": d.numeric, "shown": d.shown,
    })
}
pub fn annotation(a: &Annotation, rate: f64) -> Value {
    json!({
        "row": a.row, "start_sample": num(a.start), "end_sample": num(a.end), "ann_class": a.ann_class, "texts": a.texts,
        "start_s": time_s(a.start, rate),
    })
}
pub fn math(m: &MathState) -> Value {
    json!({
        "available": m.available, "enabled": m.enabled, "op": name(&m.op), "sources": [m.source1, m.source2],
        "selectable_sources": m.sources, "vdiv": num(m.vdiv), "vdivs": nums(&m.vdivs), "unit": m.unit, "zero": num(m.zero),
    })
}
pub fn fft(f: &FftState) -> Value {
    json!({
        "available": f.available, "enabled": f.enabled, "source": f.source, "sources": f.sources, "length": num(f.length),
        "lengths": nums(&f.lengths), "interval": num(f.interval), "intervals": nums(&f.intervals), "window": name(&f.window),
        "dc_ignored": f.dc_ignored, "y_mode": name(&f.y_mode), "dbv_range": num(f.dbv_range), "dbv_ranges": nums(&f.dbv_ranges),
        "scale": f.scale, "offset": f.offset, "bin_hz": f.bin_hz, "nyquist_hz": f.nyquist_hz,
    })
}
pub fn xy(x: &XyState) -> Value {
    json!({
        "available": x.available, "enabled": x.enabled, "x": x.x, "y": x.y, "sources": x.sources,
        "percent": x.percent, "percent_min": x.percent_min,
    })
}
pub fn display(d: &DisplayOptions) -> Value {
    json!({ "auto_scroll": d.auto_scroll, "trig_pos_middle": d.trig_pos_middle, "used_abort_data": d.used_abort_data })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_are_snake_case_and_parse_back() {
        assert_eq!(name(&DsoMeasurementKind::PositiveDuty), "positive_duty");
        assert_eq!(name(&DsoTriggerSource::Ch0AndCh1), "ch0_and_ch1");
        assert_eq!(pick(&FFT_WINDOWS, "flat-top", "w").unwrap(), FftWindow::FlatTop);
        assert_eq!(pick(&DSO_SOURCES, "CH0_AND_CH1", "s").unwrap(), DsoTriggerSource::Ch0AndCh1);
        let e = pick(&MATH_OPS, "pow", "op").unwrap_err();
        assert!(e.message.contains("add, sub, mul, div"), "{}", e.message);
    }
    #[test]
    fn whole_numbers_are_integers() {
        assert_eq!(num(3.0), json!(3));
        assert_eq!(num(0.5), json!(0.5));
        assert_eq!(time_s(1.0, 0.0), Value::Null);
        assert_eq!(time_s(5.0, 10.0), json!(0.5));
    }
}
