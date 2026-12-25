//! Decoders, search, math channels and display (design §6.6):
//! `update_analyzer`, the stacked-analyzer tools, `set_decode_range`,
//! `set_annotation_format`, `get_analyzer_state`, `wait_analyzers`,
//! `search_annotations`, `export_protocol`, `search_pattern`,
//! `get_functions`, `set_math`, `set_fft`, `set_xy`,
//! `get_display_options` and `set_display_options`.
//! PXTOOL's "analyzer" is PXStudio's decoder; an `analyzerId` is a decoder's
//! instance id.
use std::collections::BTreeMap;
use futures_util::FutureExt;
use serde_json::{Map, Value, json};
use crate::{
    api,
    error::{PxError, PxErrorCode},
    model::{AnnotationSearchQuery, DecoderSpec, DecoderState, DisplayOptions, FftPatch, MathPatch, ProtocolExportOptions, XyPatch},
};
use super::{
    Args,
    analyzers::resolve,
    files::{commit_temps, temp_sibling},
    paths,
    shape::*,
    util::{bool_arg, require_device},
};
const OPTIONS: &str = "Decoder options as an object of option id to value (see get_analyzer_options).";
fn id_prop() -> Value {
    string("The analyzer's `analyzerId` (see list_analyzers with loaded: true).")
}
pub fn tools() -> Vec<super::Tool> {
    vec![
        tool(
            "update_analyzer",
            desc("Change a loaded analyzer's `options`, `channelMap` (decoder channel id to channel index; channels you leave out keep theirs) or `label`, in place; it decodes again. Returns the analyzer as it reads back (get_analyzer_state).", &[SESSION]),
            true,
            || {
                object(
                    json!({
                        "analyzerId": id_prop(),
                        "options": { "type": "object", "description": OPTIONS },
                        "channelMap": { "type": "object", "description": "Decoder channel id to channel index." },
                        "label": string("A name for this analyzer."),
                    }),
                    &["analyzerId"],
                    true,
                )
            },
            |a| update_analyzer(a).boxed(),
        ),
        tool(
            "add_stacked_analyzer",
            desc("Stack a decoder on a loaded analyzer: it reads that analyzer's output (e.g. a protocol decoder on UART). `analyzerName` is the decoder (id, short id or name; see list_analyzers). Returns the parent analyzer, whose `stack` lists its layers.", &[SESSION]),
            true,
            || {
                object(
                    json!({
                        "analyzerId": string("The analyzer to stack on."),
                        "analyzerName": string("The stacked decoder."),
                        "options": { "type": "object", "description": OPTIONS },
                    }),
                    &["analyzerId", "analyzerName"],
                    true,
                )
            },
            |a| add_stacked_analyzer(a).boxed(),
        ),
        tool(
            "update_stacked_analyzer",
            desc("Change the `options` of layer `index` stacked on an analyzer (0 is the first above it); options you leave out keep their value. It decodes again. Returns the analyzer.", &[SESSION]),
            true,
            || {
                object(
                    json!({ "analyzerId": id_prop(), "index": nonneg("The layer, 0 first."), "options": { "type": "object", "description": OPTIONS } }),
                    &["analyzerId", "index", "options"],
                    true,
                )
            },
            |a| update_stacked_analyzer(a).boxed(),
        ),
        tool(
            "remove_stacked_analyzer",
            desc("Remove layer `index` stacked on an analyzer (0 is the first above it) and the layers above that one. Returns the analyzer.", &[SESSION]),
            true,
            || object(json!({ "analyzerId": id_prop(), "index": nonneg("The layer, 0 first.") }), &["analyzerId", "index"], true),
            |a| remove_stacked_analyzer(a).boxed(),
        ),
        tool(
            "set_decode_range",
            desc("Decode only samples `start_sample` to `end_sample`; pass neither to decode the whole capture. It decodes again. Returns the analyzer.", &[SESSION]),
            true,
            || object(json!({ "analyzerId": id_prop(), "start_sample": nonneg("The first sample."), "end_sample": nonneg("The last sample.") }), &["analyzerId"], true),
            |a| set_decode_range(a).boxed(),
        ),
        tool(
            "set_annotation_format",
            desc("Choose how numbers in an analyzer's annotations read: `hex`, `dec`, `bin` or `ascii`. It also applies to export_protocol. Returns the analyzer.", &[SESSION]),
            true,
            || object(json!({ "analyzerId": id_prop(), "format": choice(&["hex", "dec", "bin", "ascii"], "The number format.") }), &["analyzerId", "format"], true),
            |a| set_annotation_format(a).boxed(),
        ),
        tool(
            "get_analyzer_state",
            desc("Read the loaded analyzers (or one): decoder, state and progress, channels, options, rows with their annotation counts, stacked layers, decode range and annotation format. Read only.", &[SESSION]),
            true,
            || object(json!({ "analyzerId": id_prop() }), &[], true),
            |a| get_analyzer_state(a).boxed(),
        ),
        tool(
            "wait_analyzers",
            desc("Wait until every analyzer has finished decoding, up to `timeout_seconds` (default 60), then fail with `sessionBusy`. Returns the analyzers.", &[SESSION]),
            true,
            || object(json!({ "timeout_seconds": json!({ "type": "number", "minimum": 0, "description": "Seconds to wait (default 60)." }) }), &[], true),
            |a| wait_analyzers(a).boxed(),
        ),
        tool(
            "search_annotations",
            desc("Find the annotations of an analyzer whose text contains `keyword`, in time order (at most `limit`, default 100). Returns the matches and `count`, the number found. Waits for no decoder: call wait_analyzers first.", &[SESSION]),
            true,
            || {
                object(
                    json!({
                        "analyzerId": id_prop(),
                        "keyword": string("The text to look for."),
                        "row": int("Only this row (see `rows` of get_analyzer_state)."),
                        "case_sensitive": boolean("Match the case (default false)."),
                        "limit": json!({ "type": "integer", "minimum": 1, "maximum": 10000, "description": "Most matches to return (default 100)." }),
                    }),
                    &["analyzerId", "keyword"],
                    true,
                )
            },
            |a| search_annotations(a).boxed(),
        ),
        tool(
            "export_protocol",
            desc("Write an analyzer's annotations to a CSV or text file (the protocol list), optionally only some `rows`.", &[OVERWRITE, SESSION]),
            true,
            || {
                object(
                    json!({
                        "analyzerId": id_prop(),
                        "path": string("An absolute path of the file to write."),
                        "format": choice(&names(&PROTOCOL_FORMATS), "File type (default csv)."),
                        "rows": { "type": "array", "items": { "type": "integer" }, "description": "Only these rows; default all." },
                        "overwrite": boolean("Replace an existing file."),
                    }),
                    &["analyzerId", "path"],
                    true,
                )
            },
            |a| export_protocol(a).boxed(),
        ),
        tool(
            "search_pattern",
            desc("Search the captured logic data for a pattern: one condition per channel, channel 0 first, from `0` (low), `1` (high), `X` (any), `R` (rising), `F` (falling), `C` (either edge). Without `all`, it returns the next match after (or, `backward`, before) `from_sample`; with `all: true` every match, at most `limit`. Sample numbers come with `time_s`.", &[SESSION]),
            true,
            || {
                object(
                    json!({
                        "pattern": string("The pattern, e.g. XXR1."),
                        "from_sample": nonneg("Where to start (default 0, or the end when searching backward)."),
                        "backward": boolean("Search backward from `from_sample`."),
                        "all": boolean("Return every match."),
                        "limit": json!({ "type": "integer", "minimum": 1, "maximum": 100000, "description": "Most matches with `all` (default 1000)." }),
                    }),
                    &["pattern"],
                    true,
                )
            },
            |a| search_pattern(a).boxed(),
        ),
        tool(
            "get_functions",
            desc("Read the oscilloscope's math channel, FFT and XY plot: availability, settings and the values each allows. They are available in the dso work mode. Read only.", &[SESSION]),
            true,
            || object(json!({}), &[], true),
            |a| get_functions(a).boxed(),
        ),
        tool(
            "set_math",
            desc("Change the math channel (dso work mode); only the fields you pass change. Returns the math channel as it reads back.", &[SESSION]),
            true,
            || {
                object(
                    json!({
                        "enabled": boolean("Show the math channel."),
                        "op": choice(&names(&MATH_OPS), "How the sources combine."),
                        "sources": { "type": "array", "items": { "type": "integer" }, "description": "Two channel indices." },
                        "vdiv": number("Millivolts per division."),
                        "zero": number("The zero position."),
                    }),
                    &[],
                    true,
                )
            },
            |a| set_math(a).boxed(),
        ),
        tool(
            "set_fft",
            desc("Change the FFT (dso work mode); only the fields you pass change. Returns the FFT as it reads back.", &[SESSION]),
            true,
            || {
                object(
                    json!({
                        "enabled": boolean("Show the FFT."),
                        "source": int("The channel."),
                        "length": number("Transform length (one of `lengths`)."),
                        "interval": number("Sample interval (one of `intervals`)."),
                        "window": choice(&names(&FFT_WINDOWS), "The window."),
                        "dc_ignored": boolean("Leave out the DC bin."),
                        "y_mode": choice(&names(&FFT_Y_MODES), "The vertical axis."),
                        "dbv_range": number("The dBV range (one of `dbv_ranges`)."),
                    }),
                    &[],
                    true,
                )
            },
            |a| set_fft(a).boxed(),
        ),
        tool(
            "set_xy",
            desc("Change the XY plot (dso work mode); only the fields you pass change. Returns the XY plot as it reads back.", &[SESSION]),
            true,
            || {
                object(
                    json!({ "enabled": boolean("Show the XY plot."), "x": int("The X channel."), "y": int("The Y channel."), "percent": number("The plot's size in percent.") }),
                    &[],
                    true,
                )
            },
            |a| set_xy(a).boxed(),
        ),
        tool(
            "get_display_options",
            desc("Read the display options that affect data: `auto_scroll` (the view follows a running capture), `trig_pos_middle` (the trigger sits mid-screen) and `used_abort_data` (use the data of an aborted capture). Read only.", &[]),
            false,
            || object(json!({}), &[], false),
            |a| get_display_options(a).boxed(),
        ),
        tool(
            "set_display_options",
            desc("Change the display options (see get_display_options); only the fields you pass change. Returns them as they read back.", &[]),
            false,
            || {
                object(
                    json!({ "auto_scroll": boolean("Follow a running capture."), "trig_pos_middle": boolean("Trigger mid-screen."), "used_abort_data": boolean("Use the data of an aborted capture.") }),
                    &[],
                    false,
                )
            },
            |a| set_display_options(a).boxed(),
        ),
    ]
}
fn decoder_not_found(id: &str) -> PxError {
    PxError::new(PxErrorCode::DecoderNotFound, format!("no analyzer has the id {id}"))
}
async fn find(id: &str) -> Result<DecoderState, PxError> {
    require_device().await?;
    api::decoders().await?.into_iter().find(|d| d.instance_id == id).ok_or_else(|| decoder_not_found(id))
}
/// The analyzer as it reads back.
async fn analyzer(id: &str) -> Result<Value, PxError> {
    Ok(json!({ "analyzer": decoder(&find(id).await?) }))
}
fn options_arg(p: &Map<String, Value>, key: &str) -> Result<Option<BTreeMap<String, Value>>, PxError> {
    match p.get(key) {
        Some(Value::Object(o)) => {
            let mut map = BTreeMap::new();
            for (k, v) in o {
                if !(v.is_string() || v.is_number() || v.is_boolean()) {
                    return Err(PxError::invalid(format!("/{key}/{k}: expected a string, number or boolean")));
                }
                map.insert(k.clone(), v.clone());
            }
            Ok(Some(map))
        }
        None => Ok(None),
        Some(_) => Err(PxError::invalid(format!("/{key}: expected object"))),
    }
}
async fn update_analyzer(args: Args) -> Result<Value, PxError> {
    let p = &args.params;
    let id = req_str(p, "analyzerId")?;
    require_one_of(p, &["options", "channelMap", "label"])?;
    let options = options_arg(p, "options")?;
    let mut channels = find(id).await?.channels;
    if let Some(Value::Object(map)) = p.get("channelMap") {
        for (k, v) in map {
            let index = super::util::as_int(v).and_then(|i| i32::try_from(i).ok()).ok_or_else(|| PxError::invalid(format!("/channelMap/{k}: expected integer")))?;
            channels.insert(k.clone(), index);
        }
    }
    let decoder_id = find(id).await?.decoder_id;
    let spec = DecoderSpec { id: decoder_id, channels, options, label: opt_str(p, "label").map(str::to_string), stack_on: None };
    api::update_decoder(id.to_string(), spec).await?;
    analyzer(id).await
}
async fn add_stacked_analyzer(args: Args) -> Result<Value, PxError> {
    let p = &args.params;
    let (parent, name) = (req_str(p, "analyzerId")?, req_str(p, "analyzerName")?);
    find(parent).await?;
    let infos = api::available_decoders().await?;
    let info = resolve(&infos, name).ok_or_else(|| PxError::new(PxErrorCode::DecoderNotFound, format!("no decoder is called {name}")))?;
    let spec = DecoderSpec { id: info.id.clone(), options: options_arg(p, "options")?, stack_on: Some(parent.to_string()), ..Default::default() };
    api::add_decoder(spec).await?;
    analyzer(parent).await
}
async fn layer(p: &Map<String, Value>) -> Result<(String, u32), PxError> {
    let id = req_str(p, "analyzerId")?;
    let index = opt_u32(p, "index")?.ok_or_else(|| PxError::invalid("missing index"))?;
    let d = find(id).await?;
    if index as usize >= d.stack.len() {
        return Err(PxError::invalid(format!("/index: analyzer {id} has {} stacked layers", d.stack.len())));
    }
    Ok((id.to_string(), index))
}
async fn update_stacked_analyzer(args: Args) -> Result<Value, PxError> {
    let (id, index) = layer(&args.params).await?;
    let options = options_arg(&args.params, "options")?.unwrap_or_default();
    api::update_stacked_decoder(id.clone(), index, options).await?;
    analyzer(&id).await
}
async fn remove_stacked_analyzer(args: Args) -> Result<Value, PxError> {
    let (id, index) = layer(&args.params).await?;
    api::remove_stacked_decoder(id.clone(), index).await?;
    analyzer(&id).await
}
async fn set_decode_range(args: Args) -> Result<Value, PxError> {
    let p = &args.params;
    let id = req_str(p, "analyzerId")?;
    let range = match (opt_u64(p, "start_sample")?, opt_u64(p, "end_sample")?) {
        (None, None) => None,
        (Some(a), Some(b)) if a <= b => Some((a, b)),
        (Some(_), Some(_)) => return Err(PxError::invalid("start_sample is after end_sample")),
        _ => return Err(PxError::invalid("pass both start_sample and end_sample, or neither")),
    };
    find(id).await?;
    api::set_decode_range(id.to_string(), range).await?;
    analyzer(id).await
}
async fn set_annotation_format(args: Args) -> Result<Value, PxError> {
    let id = req_str(&args.params, "analyzerId")?;
    let format = req_str(&args.params, "format")?;
    find(id).await?;
    api::set_annotation_format(id.to_string(), format.to_string()).await?;
    analyzer(id).await
}
async fn get_analyzer_state(args: Args) -> Result<Value, PxError> {
    require_device().await?;
    let all = api::decoders().await?;
    let list: Vec<Value> = match opt_str(&args.params, "analyzerId") {
        Some(id) => vec![decoder(all.iter().find(|d| d.instance_id == id).ok_or_else(|| decoder_not_found(id))?)],
        None => all.iter().map(decoder).collect(),
    };
    Ok(json!({ "count": list.len(), "analyzers": list }))
}
async fn wait_analyzers(args: Args) -> Result<Value, PxError> {
    let seconds = opt_f64(&args.params, "timeout_seconds").unwrap_or(60.0);
    require_device().await?;
    let list = api::wait_for_decoders((seconds * 1000.0) as u64).await?;
    Ok(json!({ "count": list.len(), "analyzers": list.iter().map(decoder).collect::<Vec<_>>() }))
}
async fn search_annotations(args: Args) -> Result<Value, PxError> {
    let p = &args.params;
    let id = req_str(p, "analyzerId")?;
    find(id).await?;
    let rate = api::sample_config().await?.sample_rate;
    let found = api::search_annotations(AnnotationSearchQuery {
        instance_id: id.to_string(),
        keyword: req_str(p, "keyword")?.to_string(),
        row: opt_i32(p, "row")?,
        case_sensitive: opt_bool(p, "case_sensitive"),
        limit: Some(opt_u32(p, "limit")?.unwrap_or(100)),
    })
    .await?;
    Ok(json!({
        "count": num(found.count), "returned": found.items.len(), "truncated": found.truncated,
        "items": found.items.iter().map(|a| annotation(a, rate)).collect::<Vec<_>>(),
    }))
}
async fn export_protocol(args: Args) -> Result<Value, PxError> {
    let p = &args.params;
    let id = req_str(p, "analyzerId")?;
    let path = paths::output_file(req_str(p, "path")?, bool_arg(p, "overwrite").unwrap_or(false))?;
    let format = pick_opt(p, "format", &PROTOCOL_FORMATS)?;
    let rows = opt_ints(p, "rows")?;
    find(id).await?;
    paths::note_write("export_protocol", &path);
    let temp = temp_sibling(&path);
    let options = ProtocolExportOptions { path: temp.to_string_lossy().into_owned(), instance_id: id.to_string(), rows, format };
    let result = api::export_protocol(options, |_| {}).await;
    commit_temps(vec![(temp, path.clone())], result.is_ok())?;
    result?;
    let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    Ok(json!({ "status": "exported", "path": path, "bytes": bytes }))
}
async fn search_pattern(args: Args) -> Result<Value, PxError> {
    let p = &args.params;
    let pattern = req_str(p, "pattern")?;
    if pattern.is_empty() || !pattern.chars().all(|c| "01XRFCxrfc".contains(c)) {
        return Err(PxError::invalid("/pattern: one of 0 1 X R F C per channel"));
    }
    let pattern = pattern.to_ascii_uppercase();
    require_device().await?;
    let rate = api::sample_config().await?.sample_rate;
    if opt_bool(p, "all").unwrap_or(false) {
        let found = api::search_all(pattern, opt_u32(p, "limit")?.unwrap_or(1000)).await?;
        let hits: Vec<Value> = found.hits.iter().map(|h| json!({ "sample": num(*h), "time_s": time_s(*h, rate) })).collect();
        return Ok(json!({ "count": hits.len(), "truncated": found.truncated, "hits": hits }));
    }
    let backward = opt_bool(p, "backward").unwrap_or(false);
    let from = opt_u64(p, "from_sample")?.unwrap_or(if backward { u64::MAX / 2 } else { 0 });
    let hit = api::search(from, !backward, pattern).await?;
    Ok(json!({ "found": hit.is_some(), "sample": hit, "time_s": hit.map(|h| time_s(h as f64, rate)) }))
}
async fn get_functions(_: Args) -> Result<Value, PxError> {
    require_device().await?;
    let f = api::functions().await?;
    Ok(json!({ "math": math(&f.math), "fft": fft(&f.fft), "xy": xy(&f.xy) }))
}
async fn set_math(args: Args) -> Result<Value, PxError> {
    let p = &args.params;
    require_one_of(p, &["enabled", "op", "sources", "vdiv", "zero"])?;
    let patch = MathPatch {
        enabled: opt_bool(p, "enabled"),
        op: pick_opt(p, "op", &MATH_OPS)?,
        sources: opt_ints(p, "sources")?,
        vdiv: opt_f64(p, "vdiv"),
        zero: opt_f64(p, "zero"),
    };
    require_device().await?;
    api::set_math(patch).await?;
    Ok(json!({ "math": math(&api::functions().await?.math) }))
}
async fn set_fft(args: Args) -> Result<Value, PxError> {
    let p = &args.params;
    require_one_of(p, &["enabled", "source", "length", "interval", "window", "dc_ignored", "y_mode", "dbv_range"])?;
    let patch = FftPatch {
        enabled: opt_bool(p, "enabled"),
        source: opt_i32(p, "source")?,
        length: opt_f64(p, "length"),
        interval: opt_f64(p, "interval"),
        window: pick_opt(p, "window", &FFT_WINDOWS)?,
        dc_ignored: opt_bool(p, "dc_ignored"),
        y_mode: pick_opt(p, "y_mode", &FFT_Y_MODES)?,
        dbv_range: opt_f64(p, "dbv_range"),
    };
    require_device().await?;
    api::set_fft(patch).await?;
    Ok(json!({ "fft": fft(&api::functions().await?.fft) }))
}
async fn set_xy(args: Args) -> Result<Value, PxError> {
    let p = &args.params;
    require_one_of(p, &["enabled", "x", "y", "percent"])?;
    let patch = XyPatch { enabled: opt_bool(p, "enabled"), x: opt_i32(p, "x")?, y: opt_i32(p, "y")?, percent: opt_f64(p, "percent") };
    require_device().await?;
    api::set_xy(patch).await?;
    Ok(json!({ "xy": xy(&api::functions().await?.xy) }))
}
async fn get_display_options(_: Args) -> Result<Value, PxError> {
    Ok(display(&api::display_options().await?))
}
async fn set_display_options(args: Args) -> Result<Value, PxError> {
    let p = &args.params;
    require_one_of(p, &["auto_scroll", "trig_pos_middle", "used_abort_data"])?;
    let current = api::display_options().await?;
    api::set_display_options(DisplayOptions {
        auto_scroll: opt_bool(p, "auto_scroll").unwrap_or(current.auto_scroll),
        trig_pos_middle: opt_bool(p, "trig_pos_middle").unwrap_or(current.trig_pos_middle),
        used_abort_data: opt_bool(p, "used_abort_data").unwrap_or(current.used_abort_data),
    })
    .await?;
    Ok(display(&api::display_options().await?))
}
