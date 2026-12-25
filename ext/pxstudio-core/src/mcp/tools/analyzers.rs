//! `list_analyzers`, `get_analyzer_options`, `add_analyzer`,
//! `remove_analyzer` and `get_analyzer_results`. PXTOOL's "analyzer" is
//! PXStudio's decoder; an analyzer id is a decoder's instance id.
use std::{collections::BTreeMap, time::{Duration, Instant}};
use futures_util::{FutureExt, future::BoxFuture};
use serde_json::{Map, Value, json};
use crate::{
    api,
    error::{PxError, PxErrorCode},
    model::{AnnotationQuery, DecoderInfo, DecoderSpec, DecoderState},
};
use super::{
    Args,
    util::{as_int, bool_arg, require_device, str_arg, with_text},
};
type Handler = BoxFuture<'static, Result<Value, PxError>>;
/// How long `get_analyzer_results` waits for a decoder that is still running.
const DECODE_WAIT: Duration = Duration::from_secs(30);
pub fn list_analyzers(args: Args) -> Handler {
    list_analyzers_impl(args).boxed()
}
pub fn get_analyzer_options(args: Args) -> Handler {
    get_analyzer_options_impl(args).boxed()
}
pub fn add_analyzer(args: Args) -> Handler {
    add_analyzer_impl(args).boxed()
}
pub fn remove_analyzer(args: Args) -> Handler {
    remove_analyzer_impl(args).boxed()
}
pub fn get_analyzer_results(args: Args) -> Handler {
    get_analyzer_results_impl(args).boxed()
}
/// The decoder `name` means: its id (`uart_c`), the id of its C decoder
/// (`uart` for `uart_c`) or its short or long name, in any case.
pub fn resolve<'a>(infos: &'a [DecoderInfo], name: &str) -> Option<&'a DecoderInfo> {
    infos
        .iter()
        .find(|d| d.id == name)
        .or_else(|| infos.iter().find(|d| d.id.strip_suffix("_c") == Some(name)))
        .or_else(|| infos.iter().find(|d| d.id.eq_ignore_ascii_case(name) || d.name.eq_ignore_ascii_case(name) || d.long_name.eq_ignore_ascii_case(name)))
}
fn not_found(name: &str) -> PxError {
    PxError::new(PxErrorCode::DecoderNotFound, format!("no decoder is called {name}"))
}
// ---- list_analyzers ----
fn descriptor(d: &DecoderInfo) -> Value {
    let info: Vec<Value> = d
        .channels
        .iter()
        .enumerate()
        .map(|(order, c)| json!({ "id": c.id, "name": c.name, "desc": c.desc, "order": order, "is_optional": c.optional }))
        .collect();
    json!({
        "id": d.id,
        "name": d.name,
        "long_name": d.long_name,
        "channels": d.channels.iter().filter(|c| !c.optional).count(),
        "optional_channels": d.channels.iter().filter(|c| c.optional).count(),
        "channel_info": info,
    })
}
/// A decoder of the session: PXTOOL's `analyzerId` is `instance_id`.
fn loaded(d: &DecoderState) -> Value {
    json!({
        "analyzerId": d.instance_id,
        "instance_id": d.instance_id,
        "id": d.decoder_id,
        "name": d.name,
        "running": d.running,
        "progress": d.progress,
        "error": d.error,
        "missing_channels": d.missing_channels,
        "channels": d.channels,
        "options": d.options,
        "rows": d.rows.iter().map(|r| json!({ "index": r.index, "title": r.title, "count": r.count })).collect::<Vec<_>>(),
        "stack": d.stack.iter().map(|s| json!({ "id": s.decoder_id, "name": s.name, "options": s.options })).collect::<Vec<_>>(),
    })
}
async fn list_analyzers_impl(args: Args) -> Result<Value, PxError> {
    if bool_arg(&args.params, "loaded").unwrap_or(false) {
        let list: Vec<Value> = api::decoders().await?.iter().map(loaded).collect();
        let count = list.len();
        return Ok(with_text(Value::Array(list), json!({ "count": count, "loaded": true })));
    }
    let list: Vec<Value> = api::available_decoders().await?.iter().map(descriptor).collect();
    let count = list.len();
    Ok(with_text(Value::Array(list), json!({ "count": count })))
}
// ---- get_analyzer_options ----
fn options_of(d: &DecoderInfo) -> Value {
    let channels: Vec<Value> = d
        .channels
        .iter()
        .map(|c| json!({ "name": c.name, "desc": c.desc, "idn": c.id, "required": !c.optional }))
        .collect();
    let options: Vec<Value> = d
        .options
        .iter()
        .map(|o| {
            let mut v = json!({ "id": o.id, "desc": o.desc, "idn": o.id, "type": o.kind, "values": o.values });
            if let Some(default) = &o.default {
                v["default"] = default.clone();
            }
            v
        })
        .collect();
    json!({ "id": d.id, "name": d.name, "channels": channels, "options": options, "inputs": d.inputs, "outputs": d.outputs })
}
async fn get_analyzer_options_impl(args: Args) -> Result<Value, PxError> {
    let name = str_arg(&args.params, "analyzerName").ok_or_else(|| PxError::invalid("missing analyzerName"))?;
    let infos = api::available_decoders().await?;
    let d = resolve(&infos, name).ok_or_else(|| not_found(name))?;
    Ok(options_of(d))
}
// ---- add_analyzer ----
/// `settings.options` and `settings.channelMap` (or `channel_map`), plus
/// PXTOOL's older top-level `options` and `channel_map`.
fn spec_from(params: &Map<String, Value>, decoder_id: &str) -> Result<DecoderSpec, PxError> {
    let mut options: BTreeMap<String, Value> = BTreeMap::new();
    let mut channels: BTreeMap<String, i32> = BTreeMap::new();
    let mut collect = |source: &Map<String, Value>| -> Result<(), PxError> {
        for key in ["options"] {
            if let Some(Value::Object(o)) = source.get(key) {
                for (k, v) in o {
                    if v.is_string() || v.is_number() || v.is_boolean() {
                        options.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        for key in ["channelMap", "channel_map"] {
            if let Some(Value::Object(o)) = source.get(key) {
                for (k, v) in o {
                    let index = as_int(v)
                        .and_then(|i| i32::try_from(i).ok())
                        .ok_or_else(|| PxError::invalid(format!("the channel of `{k}` must be an integer")))?;
                    channels.insert(k.clone(), index);
                }
            }
        }
        Ok(())
    };
    if let Some(Value::Object(settings)) = params.get("settings") {
        collect(settings)?;
    }
    collect(params)?;
    Ok(DecoderSpec {
        id: decoder_id.to_string(),
        channels,
        options: (!options.is_empty()).then_some(options),
        label: str_arg(params, "analyzerLabel").filter(|l| !l.is_empty()).map(str::to_string),
        stack_on: str_arg(params, "stackOnAnalyzerId").filter(|l| !l.is_empty()).map(str::to_string),
    })
}
async fn add_analyzer_impl(args: Args) -> Result<Value, PxError> {
    let name = str_arg(&args.params, "analyzerName").ok_or_else(|| PxError::invalid("missing analyzerName"))?;
    require_device().await?;
    let infos = api::available_decoders().await?;
    let info = resolve(&infos, name).ok_or_else(|| not_found(name))?;
    let spec = spec_from(&args.params, &info.id)?;
    let stacked = spec.stack_on.is_some();
    let id = api::add_decoder(spec).await?;
    // The state of the decoder that now exists (a stacked one answers with
    // its parent's id).
    let state = api::decoders().await?.into_iter().find(|d| d.instance_id == id);
    let mut result = json!({ "analyzerId": id, "decoder_id": info.id, "stacked": stacked });
    if let Some(state) = state {
        result["name"] = json!(state.name);
        result["missing_channels"] = json!(state.missing_channels);
        result["channels"] = json!(state.channels);
    }
    Ok(result)
}
// ---- remove_analyzer ----
async fn remove_analyzer_impl(args: Args) -> Result<Value, PxError> {
    let id = str_arg(&args.params, "analyzerId").ok_or_else(|| PxError::invalid("missing analyzerId"))?;
    require_device().await?;
    if !api::decoders().await?.iter().any(|d| d.instance_id == id) {
        return Err(PxError::new(PxErrorCode::DecoderNotFound, format!("no analyzer has the id {id}")));
    }
    api::remove_decoder(id.to_string()).await?;
    Ok(json!({ "removed": id }))
}
// ---- get_analyzer_results ----
/// The decoder `id`, once it is no longer decoding (waits up to
/// [`DECODE_WAIT`]).
async fn settled(id: &str) -> Result<DecoderState, PxError> {
    let started = Instant::now();
    loop {
        let list = api::decoders().await?;
        let Some(d) = list.into_iter().find(|d| d.instance_id == id) else {
            return Err(PxError::new(PxErrorCode::DecoderNotFound, format!("no analyzer has the id {id}")));
        };
        if !d.running && (d.progress >= 1.0 || d.error.is_some() || d.missing_channels) {
            return Ok(d);
        }
        if started.elapsed() > DECODE_WAIT {
            return Err(PxError::new(PxErrorCode::SessionBusy, format!("analyzer {id} is still decoding ({:.0}%)", d.progress * 100.0)));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
async fn get_analyzer_results_impl(args: Args) -> Result<Value, PxError> {
    let p = &args.params;
    let id = str_arg(p, "analyzerId").ok_or_else(|| PxError::invalid("missing analyzerId"))?;
    require_device().await?;
    let decoder = settled(id).await?;
    if decoder.missing_channels {
        return Err(PxError::new(PxErrorCode::DecoderError, "the analyzer has a required channel that is not assigned"));
    }
    if let Some(error) = &decoder.error {
        return Err(PxError::new(PxErrorCode::DecoderError, error.clone()));
    }
    let max_count = p.get("maxCount").and_then(as_int).unwrap_or(1000);
    if !(1..=10_000).contains(&max_count) {
        return Err(PxError::invalid("/maxCount: must be from 1 to 10000"));
    }
    let offset = p.get("offset").and_then(as_int).unwrap_or(0);
    if offset < 0 {
        return Err(PxError::invalid("/offset: must be 0 or more"));
    }
    let query = AnnotationQuery {
        instance_id: id.to_string(),
        start: p.get("startSample").and_then(as_int).map(|v| v as f64),
        end: p.get("endSample").and_then(as_int).map(|v| v as f64),
        offset: Some(offset as f64),
        limit: Some(max_count as u32),
        order: Some("time".into()),
        ..Default::default()
    };
    let page = api::annotations(query).await?;
    let items: Vec<Value> = page
        .items
        .iter()
        .map(|a| {
            let (texts, color) = split_color(&a.texts);
            let mut v = json!({
                "start_sample": a.start, "end_sample": a.end, "ann_class": a.ann_class, "texts": texts, "row": a.row,
            });
            if let Some(color) = color {
                v["color"] = json!(color);
            }
            v
        })
        .collect();
    let returned = items.len() as f64;
    let next = offset as f64 + returned;
    let truncated = next < page.total;
    Ok(with_text(
        Value::Array(items),
        json!({
            "total": page.total,
            "offset": offset,
            "returned": returned,
            "truncated": truncated,
            "next_offset": if truncated { json!(next) } else { Value::Null },
        }),
    ))
}
/// Some decoders (UART, I2C, SPI) put a marker annotation whose only text is `color:#rrggbb`: the colour of a point
/// the view draws, not words for a reader. It leaves `texts` and is reported as `color`.
fn split_color(texts: &[String]) -> (Vec<&String>, Option<&str>) {
    let is_color = |s: &str| {
        s.strip_prefix("color:#").is_some_and(|h| matches!(h.len(), 6 | 8) && h.bytes().all(|b| b.is_ascii_hexdigit()))
    };
    let color = texts.iter().find(|s| is_color(s)).map(|s| &s["color:".len()..]);
    (texts.iter().filter(|s| !is_color(s)).collect(), color)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_color_marker_is_not_annotation_text() {
        let t = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let marker = t(&["color:#fbca47"]);
        assert_eq!(split_color(&marker), (vec![], Some("#fbca47")));
        let words = t(&["Start bit", "S", "color:blue"]);
        assert_eq!(split_color(&words), (vec![&words[0], &words[1], &words[2]], None));
    }
    use crate::model::DecoderChannel;
    fn info(id: &str, name: &str, long: &str) -> DecoderInfo {
        DecoderInfo {
            id: id.into(),
            name: name.into(),
            long_name: long.into(),
            channels: vec![DecoderChannel { id: "rx".into(), name: "RX".into(), desc: "d".into(), optional: false }],
            ..Default::default()
        }
    }
    #[test]
    fn a_decoder_is_found_by_id_c_less_id_or_name() {
        let list = [info("i2c_c", "I²C", "Inter-Integrated Circuit"), info("uart_c", "UART", "Universal asynchronous receiver/transmitter")];
        assert_eq!(resolve(&list, "uart_c").unwrap().id, "uart_c");
        assert_eq!(resolve(&list, "uart").unwrap().id, "uart_c");
        assert_eq!(resolve(&list, "UART").unwrap().id, "uart_c");
        assert_eq!(resolve(&list, "Inter-Integrated Circuit").unwrap().id, "i2c_c");
        assert!(resolve(&list, "spi").is_none());
    }
    #[test]
    fn settings_and_the_older_top_level_keys_make_the_spec() {
        let p = json!({
            "analyzerName": "uart",
            "analyzerLabel": "Console",
            "settings": { "options": { "baudrate": 115200, "parity": "none" }, "channelMap": { "rx": 5 } },
            "channel_map": { "tx": 6.0 },
            "options": { "format": "hex", "skipped": [1] },
            "stackOnAnalyzerId": "x",
        });
        let spec = spec_from(p.as_object().unwrap(), "uart_c").unwrap();
        assert_eq!(spec.id, "uart_c");
        assert_eq!(spec.channels, BTreeMap::from([("rx".to_string(), 5), ("tx".to_string(), 6)]));
        let options = spec.options.unwrap();
        assert_eq!(options.len(), 3, "{options:?}");
        assert_eq!(options["baudrate"], json!(115200));
        assert_eq!(spec.label.as_deref(), Some("Console"));
        assert_eq!(spec.stack_on.as_deref(), Some("x"));
        let bad = json!({ "settings": { "channelMap": { "rx": "five" } } });
        assert_eq!(spec_from(bad.as_object().unwrap(), "uart_c").unwrap_err().code, PxErrorCode::InvalidRequest);
        let none = spec_from(&Map::new(), "uart_c").unwrap();
        assert!(none.options.is_none() && none.channels.is_empty() && none.label.is_none());
    }
    #[test]
    fn the_descriptor_counts_required_and_optional_channels() {
        let mut d = info("uart_c", "UART", "UART");
        d.channels.push(DecoderChannel { id: "tx".into(), name: "TX".into(), desc: "".into(), optional: true });
        let v = descriptor(&d);
        assert_eq!((v["channels"].clone(), v["optional_channels"].clone()), (json!(1), json!(1)));
        assert_eq!(v["channel_info"][1]["order"], 1);
        assert_eq!(v["channel_info"][1]["is_optional"], true);
        let o = options_of(&d);
        assert_eq!(o["channels"][0]["required"], true);
        assert_eq!(o["channels"][1]["required"], false);
    }
}
