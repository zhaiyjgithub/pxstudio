//! Sessions and files (design §6.3): `list_sessions`, `create_session`,
//! `activate_session`, `load_config`, `store_config`, `default_config`,
//! `list_export_formats` and `export_data` (a job, see `mcp/jobs.rs`).
use futures_util::FutureExt;
use serde_json::{Value, json};
use crate::{
    api,
    error::{PxError, PxErrorCode},
    model::{ExportOptionValue, ExportOptions},
};
use super::{
    Args,
    files::{commit_temps, temp_sibling},
    paths,
    shape::*,
    util::{bool_arg, require_device},
};
pub fn tools() -> Vec<super::Tool> {
    vec![
        tool(
            "list_sessions",
            desc("List the app's sessions (tabs) in tab order: `session_id`, title, kind, device name, `active`, `running` (a capture runs), `have_data`. Read only.", &[]),
            false,
            || object(json!({}), &[], false),
            |a| list_sessions(a).boxed(),
        ),
        tool(
            "create_session",
            desc("Create a session (a new tab) and make it the active one. Without `path` it opens the demo device; with a `path` to a .dsl file it opens that capture and restores its decoders. Side effect: the session that was active stops its capture (it stays open). Returns the new `session_id`.", &[]),
            false,
            || object(json!({ "path": string("An absolute path to a .dsl file; omit for the demo device.") }), &[], false),
            |a| create_session(a).boxed(),
        ),
        tool(
            "activate_session",
            desc("Make session `id` the active one, as a click on its tab does. Side effect: the capture of the session that was active stops. Returns the sessions.", &[]),
            false,
            || object(json!({ "id": int("The `session_id` from list_sessions.") }), &["id"], false),
            |a| activate_session(a).boxed(),
        ),
        tool(
            "load_config",
            desc("Apply a .dsc session configuration file (device options, channels, trigger, decoders) to the session. Fails when it was made for another device or mode. Parts that do not fit are listed in `skipped`. The path must be absolute and the file must exist.", &[SESSION]),
            true,
            || object(json!({ "path": string("An absolute path to a .dsc file.") }), &["path"], true),
            |a| load_config(a).boxed(),
        ),
        tool(
            "store_config",
            desc("Write the session's configuration (device, options, channels, trigger, decoders) to a .dsc file.", &[OVERWRITE, SESSION]),
            true,
            || object(json!({ "path": string("An absolute path of the .dsc file to write."), "overwrite": boolean("Replace an existing file.") }), &["path"], true),
            |a| store_config(a).boxed(),
        ),
        tool(
            "default_config",
            desc("Reset the session to the driver's default configuration: its shipped profile, or a reset of decoders, channels and the logic trigger. Decoders are removed. Returns what was applied or skipped.", &[SESSION]),
            true,
            || object(json!({}), &[], true),
            |a| default_config(a).boxed(),
        ),
        tool(
            "list_export_formats",
            desc("List the export formats of `export_data`: `id`, description, file extensions, whether it exports logic and analog channels, and its options (`id`, kind, default, choices). Read only.", &[]),
            false,
            || object(json!({}), &[], false),
            |a| list_export_formats(a).boxed(),
        ),
        tool(
            "export_data",
            desc("Export the captured data to one file in a format of list_export_formats (default: the first). Optional sample range, channels and format options. Without `wait` it answers at once with a job ({job_id, state, kind}): poll get_job for the result, cancel_job to cancel (a file being written may still be completed). With `wait: true` it answers with the result. Requires captured data and no capture running.", &[OVERWRITE, SESSION]),
            true,
            || {
                object(
                    json!({
                        "path": string("An absolute path of the file to write."),
                        "format": string("A format `id` from list_export_formats."),
                        "start_sample": nonneg("First sample to export."),
                        "end_sample": nonneg("Last sample to export."),
                        "channels": { "type": "array", "items": { "type": "integer" }, "description": "Channel indices; default: every enabled channel." },
                        "original": boolean("Export the data as captured, without the glitch filter."),
                        "options": { "type": "array", "description": "Format options.", "items": {
                            "type": "object", "required": ["id", "value"], "properties": { "id": string("The option id."), "value": { "type": ["boolean", "number", "string"] } } } },
                        "overwrite": boolean("Replace an existing file."),
                        "wait": boolean("Wait for the export to finish and return its result (otherwise the answer is {job_id, state}; poll get_job). Default false."),
                    }),
                    &["path"],
                    true,
                )
            },
            |a| export_data(a).boxed(),
        ),
    ]
}
async fn sessions_json() -> Result<Value, PxError> {
    let list: Vec<Value> = api::sessions().await?.iter().map(session).collect();
    Ok(json!({ "count": list.len(), "sessions": list }))
}
async fn list_sessions(_: Args) -> Result<Value, PxError> {
    sessions_json().await
}
async fn create_session(args: Args) -> Result<Value, PxError> {
    let path = match opt_str(&args.params, "path") {
        Some(p) => paths::input_file(p)?.to_string_lossy().into_owned(),
        None => String::new(),
    };
    let reading = !path.is_empty();
    let (id, decoders) = api::create_session(path.clone()).await?;
    if reading {
        // The file is read as an instant capture: wait until it is in.
        let started = std::time::Instant::now();
        while api::capture_status().await?.state.is_running() {
            if started.elapsed() > std::time::Duration::from_secs(120) {
                return Err(PxError::new(PxErrorCode::SessionBusy, "timed out reading the file"));
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    let mut v = sessions_json().await?;
    v["session_id"] = json!(id);
    v["decoders"] = json!(decoders.iter().map(decoder_load).collect::<Vec<_>>());
    Ok(v)
}
async fn activate_session(args: Args) -> Result<Value, PxError> {
    let id = i32::try_from(req_int(&args.params, "id")?).map_err(|_| PxError::invalid("/id: out of range"))?;
    if !api::sessions().await?.iter().any(|s| s.id == id) {
        return Err(PxError::invalid(format!("no session has id {id}")));
    }
    api::activate_session(id).await?;
    sessions_json().await
}
async fn load_config(args: Args) -> Result<Value, PxError> {
    let path = paths::input_file(req_str(&args.params, "path")?)?;
    require_device().await?;
    Ok(config_load(&api::load_config(path.to_string_lossy().into_owned()).await?))
}
async fn store_config(args: Args) -> Result<Value, PxError> {
    let path = paths::output_file(req_str(&args.params, "path")?, bool_arg(&args.params, "overwrite").unwrap_or(false))?;
    require_device().await?;
    paths::note_write("store_config", &path);
    let temp = temp_sibling(&path);
    let result = api::store_config(temp.to_string_lossy().into_owned()).await;
    commit_temps(vec![(temp, path.clone())], result.is_ok())?;
    result?;
    Ok(json!({ "status": "stored", "path": path }))
}
async fn default_config(_: Args) -> Result<Value, PxError> {
    require_device().await?;
    Ok(config_load(&api::default_config().await?))
}
async fn list_export_formats(_: Args) -> Result<Value, PxError> {
    let list: Vec<Value> = api::export_formats()
        .await?
        .iter()
        .map(|f| {
            json!({
                "id": f.id, "description": f.description, "extensions": f.extensions, "logic": f.logic, "analog": f.analog,
                "options": f.options.iter().map(|o| json!({
                    "id": o.id, "name": o.name, "description": o.description, "kind": name(&o.kind),
                    "default": o.bool_default.map(Value::from).or(o.number_default.map(Value::from)).or(o.text_default.clone().map(Value::from)),
                    "choices": o.choices,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(json!({ "count": list.len(), "formats": list }))
}
async fn export_data(args: Args) -> Result<Value, PxError> {
    let p = &args.params;
    let path = paths::output_file(req_str(p, "path")?, bool_arg(p, "overwrite").unwrap_or(false))?;
    let (start, end) = (opt_u64(p, "start_sample")?, opt_u64(p, "end_sample")?);
    if let (Some(a), Some(b)) = (start, end) {
        if a > b {
            return Err(PxError::invalid("start_sample is after end_sample"));
        }
    }
    let mut options = Vec::new();
    if let Some(Value::Array(list)) = p.get("options") {
        for item in list {
            let id = item["id"].as_str().unwrap_or_default().to_string();
            let mut o = ExportOptionValue { id, ..Default::default() };
            match &item["value"] {
                Value::Bool(b) => o.bool_value = Some(*b),
                Value::Number(n) => o.number_value = n.as_f64(),
                Value::String(s) => o.text_value = Some(s.clone()),
                _ => return Err(PxError::invalid("/options: a value is a boolean, number or string")),
            }
            options.push(o);
        }
    }
    require_device().await?;
    let formats = api::export_formats().await?;
    let format = match opt_str(p, "format") {
        Some(f) if formats.iter().any(|x| x.id == f) => f.to_string(),
        Some(f) => {
            let all: Vec<&str> = formats.iter().map(|x| x.id.as_str()).collect();
            return Err(PxError::invalid(format!("/format: expected one of {}, not `{f}`", all.join(", "))));
        }
        None => formats.first().map(|f| f.id.clone()).unwrap_or_default(),
    };
    let status = api::capture_status().await?;
    if status.state.is_running() {
        return Err(PxError::new(PxErrorCode::SessionBusy, "a capture is running; stop it before exporting"));
    }
    if !status.have_data {
        return Err(PxError::new(PxErrorCode::NoData, "there is no captured data to export"));
    }
    paths::note_write("export_data", &path);
    let temp = temp_sibling(&path);
    let request = ExportOptions {
        path: temp.to_string_lossy().into_owned(),
        format: Some(format.clone()),
        start_sample: start.map(|v| v as f64),
        end_sample: end.map(|v| v as f64),
        channels: super::shape::opt_ints(p, "channels")?,
        original: opt_bool(p, "original"),
        options: (!options.is_empty()).then_some(options),
    };
    let wait = bool_arg(p, "wait").unwrap_or(false);
    crate::mcp::jobs::run_job("export_data", wait, &args.cancel, move |_job| {
        let result = futures_executor::block_on(api::export(request, |_| {}));
        commit_temps(vec![(temp, path.clone())], result.is_ok())?;
        result?;
        let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        Ok(json!({ "status": "exported", "path": path, "format": format, "bytes": bytes }))
    })
}
