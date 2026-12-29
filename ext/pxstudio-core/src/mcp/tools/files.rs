//! `load_capture`, `save_capture`, `close_capture`, `export_raw_data_csv`,
//! `export_raw_data_binary` and `export_data_table_csv`, with the path rules
//! of `paths.rs`. Every tool that writes also takes `overwrite: true`
//! (not in PXTOOL's schema; see `README.md`).
use std::path::PathBuf;
use futures_util::{FutureExt, future::BoxFuture};
use serde_json::{Value, json};
use crate::{
    api,
    error::{PxError, PxErrorCode},
    model::{ExportOptions, ProtocolExportFormat, ProtocolExportOptions, TraceKind},
};
use super::{
    Args,
    paths,
    util::{active_session_id, as_int, bool_arg, int_list, require_device, str_arg},
};
type Handler = BoxFuture<'static, Result<Value, PxError>>;
pub fn load_capture(args: Args) -> Handler {
    load_capture_impl(args).boxed()
}
pub fn save_capture(args: Args) -> Handler {
    save_capture_impl(args).boxed()
}
pub fn close_capture(args: Args) -> Handler {
    close_capture_impl(args).boxed()
}
pub fn export_raw_data_csv(args: Args) -> Handler {
    export_raw(args, "csv", "csv").boxed()
}
pub fn export_raw_data_binary(args: Args) -> Handler {
    export_raw(args, "binary", "bin").boxed()
}
pub fn export_data_table_csv(args: Args) -> Handler {
    export_data_table_csv_impl(args).boxed()
}
fn overwrite(args: &Args) -> bool {
    bool_arg(&args.params, "overwrite").unwrap_or(false)
}
// ---- load_capture ----
async fn load_capture_impl(args: Args) -> Result<Value, PxError> {
    let path = str_arg(&args.params, "filepath").ok_or_else(|| PxError::invalid("missing filepath"))?;
    let path = paths::input_file(path)?;
    let (session_id, decoders) = api::create_session(path.to_string_lossy().into_owned()).await?;
    // The file is read as an instant capture: wait until it is in.
    let started = std::time::Instant::now();
    while api::capture_status().await?.state.is_running() {
        if started.elapsed() > std::time::Duration::from_secs(120) {
            return Err(PxError::new(PxErrorCode::SessionBusy, "timed out reading the file"));
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let decoders: Vec<Value> = decoders
        .iter()
        .map(|d| json!({ "saved_id": d.saved_id, "decoder_id": d.resolved_id, "analyzerId": d.instance_id, "missing_channels": d.missing_channels, "error": d.error }))
        .collect();
    Ok(json!({ "status": "loaded", "session_id": session_id, "path": path, "decoders": decoders }))
}
// ---- save_capture ----
async fn save_capture_impl(args: Args) -> Result<Value, PxError> {
    let path = str_arg(&args.params, "filepath").ok_or_else(|| PxError::invalid("missing filepath"))?;
    let path = paths::output_file(path, overwrite(&args))?;
    require_device().await?;
    let status = api::capture_status().await?;
    if status.state.is_running() {
        return Err(PxError::new(PxErrorCode::SessionBusy, "a capture is running; stop it before saving"));
    }
    if !status.have_data {
        return Err(PxError::new(PxErrorCode::NoData, "there is no captured data to save"));
    }
    paths::note_write("save_capture", &path);
    let temp = temp_sibling(&path);
    let result = api::save(temp.to_string_lossy().into_owned(), |_| {}).await;
    commit_temps(vec![(temp, path.clone())], result.is_ok())?;
    result?;
    Ok(json!({ "status": "saved", "path": path }))
}
/// A hidden sibling of `path` (same folder, same extension) that a writer
/// fills; it replaces `path` only when the write succeeded, so a failed
/// overwrite leaves the old file alone.
pub(super) fn temp_sibling(path: &std::path::Path) -> PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let temp = format!(".pxstudio-tmp-{}-{name}", std::process::id());
    let _ = std::fs::remove_file(path.with_file_name(&temp));
    path.with_file_name(temp)
}
/// Moves each temp file over its target when `ok`, else deletes the temps.
pub(super) fn commit_temps(files: Vec<(PathBuf, PathBuf)>, ok: bool) -> Result<(), PxError> {
    if !ok {
        for (temp, _) in &files {
            let _ = std::fs::remove_file(temp);
        }
        return Ok(());
    }
    let mut failure = None;
    for (temp, path) in &files {
        if let Err(e) = std::fs::rename(temp, path) {
            let _ = std::fs::remove_file(temp);
            failure.get_or_insert_with(|| PxError::new(PxErrorCode::ExportFailed, format!("cannot replace {}: {e}", path.display())));
        }
    }
    failure.map_or(Ok(()), Err)
}
// ---- close_capture ----
async fn close_capture_impl(args: Args) -> Result<Value, PxError> {
    let sessions = api::sessions().await?;
    let target = args.session_id.or(active_session_id().await?);
    let Some(id) = target else {
        return Err(PxError::new(PxErrorCode::MissingDevice, "there is no session"));
    };
    let status = api::capture_status().await?;
    let mut stopped = false;
    if status.state.is_running() {
        api::stop_capture().await?;
        stopped = true;
    }
    // The last session cannot be closed: it stays, with its data, as in
    // PXTOOL, where closing a capture only stops it.
    let closed = sessions.len() > 1;
    if closed {
        api::close_session(id).await?;
    }
    let active = active_session_id().await?;
    Ok(json!({ "closed": closed, "stopped": stopped, "session_id": id, "active_session_id": active }))
}
// ---- raw data ----
/// What a raw-data export writes: the file, and the logic channels in it
/// (`None`: every enabled channel).
struct Target {
    path: PathBuf,
    channels: Option<Vec<i32>>,
}
/// The files `export_raw_data_*` writes and which channels each holds.
/// CSV: a file per listed digital channel (`channel_<n>.csv`, PXTOOL's
/// names); the analog channels share `analog.csv`; with no channel listed,
/// `raw_data.<ext>` holds every enabled channel. Binary is one file.
fn targets(dir: &std::path::Path, ext: &str, per_channel: bool, digital: &[i32], analog: &[i32]) -> Vec<Target> {
    let file = |name: String| dir.join(name);
    if digital.is_empty() && analog.is_empty() {
        return vec![Target { path: file(format!("raw_data.{ext}")), channels: None }];
    }
    if !per_channel {
        // The channel subset is for logic data; with analog channels listed the file holds them all.
        let channels = analog.is_empty().then(|| digital.to_vec());
        return vec![Target { path: file(format!("raw_data.{ext}")), channels }];
    }
    let mut list: Vec<Target> = digital.iter().map(|c| Target { path: file(format!("channel_{c}.{ext}")), channels: Some(vec![*c]) }).collect();
    if !analog.is_empty() {
        list.push(Target { path: file(format!("analog.{ext}")), channels: None });
    }
    list
}
async fn export_raw(args: Args, format: &'static str, ext: &'static str) -> Result<Value, PxError> {
    let tool = if format == "csv" { "export_raw_data_csv" } else { "export_raw_data_binary" };
    let p = &args.params;
    let dir = str_arg(p, "directory").ok_or_else(|| PxError::invalid("missing directory"))?;
    let dir = paths::output_dir(dir)?;
    let digital = int_list(p, "digitalChannels")?;
    let analog = int_list(p, "analogChannels")?;
    if let Some(r) = p.get("analogDownsampleRatio").and_then(as_int) {
        if r < 1 {
            return Err(PxError::invalid("/analogDownsampleRatio: must be 1 or more"));
        }
    }
    require_device().await?;
    if !api::capture_status().await?.have_data {
        return Err(PxError::new(PxErrorCode::NoData, "there is no captured data to export"));
    }
    // Channels must exist, and be of the kind they are listed under.
    let traces = api::traces().await?;
    for (list, logic) in [(&digital, true), (&analog, false)] {
        for c in list {
            if !traces.iter().any(|t| t.index == *c && (t.kind == TraceKind::Logic) == logic) {
                let kind = if logic { "digital" } else { "analog" };
                return Err(PxError::new(PxErrorCode::ChannelNotFound, format!("no {kind} channel {c}")));
            }
        }
    }
    let targets = targets(&dir, ext, format == "csv", &digital, &analog);
    let over = overwrite(&args);
    for t in &targets {
        paths::check_free(&t.path, over)?;
    }
    paths::make_dir(&dir)?;
    // Every file is written beside its target first and moved in once all
    // of them are done, so a failure leaves the old set as it was.
    let mut staged = Vec::new();
    let mut written = Vec::new();
    let mut failure = None;
    for t in targets {
        paths::note_write(tool, &t.path);
        let temp = temp_sibling(&t.path);
        let options = ExportOptions {
            path: temp.to_string_lossy().into_owned(),
            format: Some(format.to_string()),
            channels: t.channels,
            ..Default::default()
        };
        let result = api::export(options, |_| {}).await;
        staged.push((temp, t.path.clone()));
        written.push(t.path);
        if let Err(e) = result {
            failure = Some(e);
            break;
        }
    }
    commit_temps(staged, failure.is_none())?;
    if let Some(e) = failure {
        return Err(e);
    }
    Ok(json!({ "directory": dir, "files": written }))
}
// ---- export_data_table_csv ----
/// PXTOOL's `radixType` (1 binary, 2 decimal, 3 hex, 4 ascii) as the
/// annotation format name; 0 or absent leaves the decoder's own.
fn radix_format(radix: i64) -> Result<Option<&'static str>, PxError> {
    match radix {
        0 => Ok(None),
        1 => Ok(Some("bin")),
        2 => Ok(Some("dec")),
        3 => Ok(Some("hex")),
        4 => Ok(Some("ascii")),
        other => Err(PxError::invalid(format!("radixType is 1 to 4, not {other}"))),
    }
}
async fn export_data_table_csv_impl(args: Args) -> Result<Value, PxError> {
    let p = &args.params;
    let path = str_arg(p, "filepath").ok_or_else(|| PxError::invalid("missing filepath"))?;
    let path = paths::output_file(path, overwrite(&args))?;
    // PXTOOL exports the first analyzer of the list.
    let first = p.get("analyzers").and_then(Value::as_array).and_then(|a| a.first()).and_then(Value::as_object);
    let radix = radix_format(first.and_then(|f| f.get("radixType")).and_then(as_int).unwrap_or(0))?;
    require_device().await?;
    let decoders = api::decoders().await?;
    let id = match first.and_then(|f| f.get("analyzerId")).and_then(Value::as_str).filter(|s| !s.is_empty()) {
        Some(id) => id.to_string(),
        None if decoders.len() == 1 => decoders[0].instance_id.clone(),
        None => return Err(PxError::invalid("name the analyzer in analyzers[0].analyzerId")),
    };
    let Some(decoder) = decoders.iter().find(|d| d.instance_id == id) else {
        return Err(PxError::new(PxErrorCode::DecoderNotFound, format!("no analyzer has the id {id}")));
    };
    if decoder.running {
        return Err(PxError::new(PxErrorCode::SessionBusy, "the analyzer is still decoding"));
    }
    let previous = decoder.format.clone();
    if let Some(format) = radix.filter(|f| *f != previous) {
        api::set_annotation_format(id.clone(), format.to_string()).await?;
    }
    paths::note_write("export_data_table_csv", &path);
    let temp = temp_sibling(&path);
    let result = api::export_protocol(
        ProtocolExportOptions {
            path: temp.to_string_lossy().into_owned(),
            instance_id: id.clone(),
            rows: None,
            format: Some(ProtocolExportFormat::Csv),
        },
        |_| {},
    )
    .await;
    // The radix is for this export only.
    if radix.is_some_and(|f| f != previous) {
        let _ = api::set_annotation_format(id.clone(), previous).await;
    }
    commit_temps(vec![(temp, path.clone())], result.is_ok())?;
    result?;
    Ok(json!({ "status": "exported", "path": path, "analyzerId": id }))
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    #[test]
    fn csv_targets_follow_pxtools_names() {
        let dir = Path::new("/out");
        let t = targets(dir, "csv", true, &[0, 3], &[]);
        // Paths compare by component, so the separator Windows joins with (`\`) matches too.
        let names: Vec<_> = t.iter().map(|t| t.path.clone()).collect();
        assert_eq!(names, [Path::new("/out/channel_0.csv"), Path::new("/out/channel_3.csv")]);
        assert_eq!(t[1].channels, Some(vec![3]));
        let t = targets(dir, "csv", true, &[1], &[2]);
        assert_eq!(t.len(), 2);
        assert_eq!(t[1].path, Path::new("/out/analog.csv"));
        assert_eq!(t[1].channels, None);
    }
    #[test]
    fn with_no_channels_everything_goes_to_one_file() {
        let t = targets(Path::new("/out"), "csv", true, &[], &[]);
        assert_eq!((t.len(), t[0].path.clone(), t[0].channels.clone()), (1, PathBuf::from("/out/raw_data.csv"), None));
        let t = targets(Path::new("/out"), "bin", false, &[0, 1], &[]);
        assert_eq!((t.len(), t[0].path.clone(), t[0].channels.clone()), (1, PathBuf::from("/out/raw_data.bin"), Some(vec![0, 1])));
    }
    #[test]
    fn failed_write_keeps_the_old_file() {
        let dir = std::env::temp_dir().join(format!("pxs-files-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("a.csv");
        std::fs::write(&target, "old").unwrap();
        let temp = temp_sibling(&target);
        std::fs::write(&temp, "partial").unwrap();
        commit_temps(vec![(temp.clone(), target.clone())], false).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "old");
        assert!(!temp.exists());
        std::fs::write(&temp, "new").unwrap();
        commit_temps(vec![(temp, target.clone())], true).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "new");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn radix_types() {
        assert_eq!(radix_format(0).unwrap(), None);
        assert_eq!(radix_format(3).unwrap(), Some("hex"));
        assert_eq!(radix_format(4).unwrap(), Some("ascii"));
        assert_eq!(radix_format(9).unwrap_err().code, PxErrorCode::InvalidRequest);
    }
}
