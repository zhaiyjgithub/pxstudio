//! The log tools (design §6.8, R7, R9): `list_log_files`, `query_log`,
//! `log_summary`, `group_log_errors`, `log_around` and `compare_log_runs`.
//! They read the structured log (`log::query`), so none of them needs a
//! device or a session. The functions ending in `_impl` take the data, so the
//! tests run them on constructed logs.
use std::{collections::HashMap, io};
use futures_util::{FutureExt, future::BoxFuture};
use serde_json::{Map, Value, json};
use crate::{
    error::{PxError, PxErrorCode},
    log::{
        self, Level,
        classify::{self, Group},
        query::{self, Data, DEFAULT_LIMIT, Filter, MAX_LIMIT},
        record::{format_ts, now_ms, parse_ts},
    },
};
use super::{
    Args, Tool,
    util::{as_int, f64_arg, str_arg},
};
type Handler = BoxFuture<'static, Result<Value, PxError>>;
/// The most seconds `log_around` looks before and after.
const MAX_AROUND_S: f64 = 60.0;
/// Rows of `group_log_errors` and the lists of `compare_log_runs`.
const DEFAULT_GROUPS: usize = 50;
const MAX_GROUPS: usize = 500;
const DEFAULT_AROUND_LIMIT: usize = 200;
const LEVELS: [&str; 5] = ["error", "warning", "info", "debug", "detail"];
pub fn tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "list_log_files",
            description: "List PXStudio's log files, one per start of the app, newest first: `name`, `start`, `end` (ISO times; for the current file, now), `count` (records), `bytes` and `current`. Use `name` as the `file` argument of the other log tools.",
            schema: schema_list,
            session: false,
            handler: list_log_files,
        },
        Tool {
            name: "query_log",
            description: "Query the structured log (JSON lines: `ts`, `level`, `source`, `module`, `session`, `msg` and extra fields). `file` defaults to the current start's log. Filters: `from`/`to` (ISO times), `min_level` (at least this serious: error, warning, info, debug, detail), `source`, `module`, `session`, `contains` (text in the message, any case). Paged: `limit` (default 100, at most 1000) and `cursor`; pass the result's `next_cursor` to get the next page (null on the last page). When saving to the file is off, the current log is read from the memory buffer (the last 5000 records) and `source_of_data` is `memory`.",
            schema: schema_query,
            session: false,
            handler: query_log,
        },
        Tool {
            name: "log_summary",
            description: "Summarize a log file: record counts per level and per `source`, the first and last time, and the latest 20 errors and warnings (newest first). `file` defaults to the current start's log (from memory when saving to the file is off).",
            schema: schema_file,
            session: false,
            handler: log_summary,
        },
        Tool {
            name: "group_log_errors",
            description: "Group the errors and warnings of a log by template: numbers, 0x addresses, UUIDs and quoted paths in the message become <n>, <hex>, <id>, <path>, so messages that differ only in those fall in one group. Each group has `template`, `module`, `count`, `first` and `last` time, `level` (the most serious seen), `source` and one `example`. Most frequent first. `min_level` defaults to warning; `limit` defaults to 50 (at most 500).",
            schema: schema_group,
            session: false,
            handler: group_log_errors,
        },
        Tool {
            name: "log_around",
            description: "Return the log around a moment, with warnings and errors flagged (`flagged`) and counted. Give either `time` (ISO), the window being `before_s` and `after_s` around it (default 5 each), or `session` and `capture_index` (the `capture_index` of the `capture started` / `capture ended` records, also the `capture_id` that start_capture returns): the window is the capture plus `before_s`/`after_s` (default 0). Both are at most 60 s. Optional `min_level` and `limit` (default 200, at most 1000); `file` defaults to the current start's log.",
            schema: schema_around,
            session: false,
            handler: log_around,
        },
        Tool {
            name: "compare_log_runs",
            description: "Compare the errors and warnings of two starts of the app: the categories (templates, as in group_log_errors) only in `file_a`, only in `file_b`, and in both with the counts of each side. `min_level` defaults to warning; `limit` (default 50, at most 500) caps each list; the totals are given too.",
            schema: schema_compare,
            session: false,
            handler: compare_log_runs,
        },
    ]
}
// ---- schemas ----
fn schema_list() -> Value {
    json!({ "type": "object", "properties": {} })
}
fn file_property() -> Value {
    json!({ "type": "string", "description": "A log file's name from list_log_files; default: the current start's log" })
}
fn level_property() -> Value {
    json!({ "type": "string", "enum": LEVELS, "description": "At least this serious" })
}
fn schema_file() -> Value {
    json!({ "type": "object", "properties": { "file": file_property() } })
}
fn schema_query() -> Value {
    json!({
        "type": "object",
        "properties": {
            "file": file_property(),
            "from": { "type": "string", "description": "ISO time, e.g. 2026-12-23T11:27:05Z; records at or after it" },
            "to": { "type": "string", "description": "ISO time; records at or before it" },
            "min_level": level_property(),
            "source": { "type": "string", "description": "e.g. app, core, sr, decoder, ui, mcp" },
            "module": { "type": "string" },
            "session": { "type": "integer" },
            "contains": { "type": "string", "description": "Text in the message, any case" },
            "limit": { "type": "integer", "minimum": 1, "maximum": MAX_LIMIT, "default": DEFAULT_LIMIT },
            "cursor": { "type": "integer", "minimum": 0, "description": "The previous result's next_cursor" },
        },
    })
}
fn schema_group() -> Value {
    json!({
        "type": "object",
        "properties": {
            "file": file_property(),
            "min_level": level_property(),
            "limit": { "type": "integer", "minimum": 1, "maximum": MAX_GROUPS, "default": DEFAULT_GROUPS },
        },
    })
}
fn schema_around() -> Value {
    json!({
        "type": "object",
        "properties": {
            "file": file_property(),
            "time": { "type": "string", "description": "ISO time to look around" },
            "session": { "type": "integer", "description": "With capture_index: the session of the capture" },
            "capture_index": { "type": "integer", "minimum": 1, "description": "Which capture of the session, as in the capture started record" },
            "before_s": { "type": "number", "minimum": 0, "maximum": MAX_AROUND_S },
            "after_s": { "type": "number", "minimum": 0, "maximum": MAX_AROUND_S },
            "min_level": level_property(),
            "limit": { "type": "integer", "minimum": 1, "maximum": MAX_LIMIT, "default": DEFAULT_AROUND_LIMIT },
        },
    })
}
fn schema_compare() -> Value {
    json!({
        "type": "object",
        "properties": {
            "file_a": { "type": "string", "description": "A log file's name from list_log_files" },
            "file_b": { "type": "string", "description": "A log file's name from list_log_files" },
            "min_level": level_property(),
            "limit": { "type": "integer", "minimum": 1, "maximum": MAX_GROUPS, "default": DEFAULT_GROUPS },
        },
        "required": ["file_a", "file_b"],
    })
}
// ---- helpers ----
fn io_error(e: io::Error) -> PxError {
    PxError::new(PxErrorCode::InternalError, format!("the log cannot be read: {e}"))
}
/// The data of `file` (the current log when `None`) of this process.
fn live(file: Option<&str>) -> Result<(Data, Option<String>), PxError> {
    let o = log::options();
    if o.save_to_file {
        log::flush();
    }
    query::resolve(&o.dir, &o.path, o.save_to_file, file, &log::recent)
}
fn time_arg(params: &Map<String, Value>, key: &str) -> Result<Option<u64>, PxError> {
    match str_arg(params, key) {
        None => Ok(None),
        Some(text) => parse_ts(text).map(Some).ok_or_else(|| PxError::invalid(format!("/{key}: expected an ISO time such as 2026-12-23T11:27:05Z"))),
    }
}
fn level_arg(params: &Map<String, Value>, key: &str) -> Option<Level> {
    str_arg(params, key).and_then(Level::parse)
}
fn limit_arg(params: &Map<String, Value>, default: usize, max: usize) -> usize {
    params.get("limit").and_then(as_int).map_or(default, |n| usize::try_from(n).unwrap_or(default).clamp(1, max))
}
fn iso(ms: Option<u64>) -> Value {
    ms.map_or(Value::Null, |ms| json!(format_ts(ms)))
}
fn data_header(data: &Data, name: &Option<String>) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("file".into(), json!(name));
    m.insert("source_of_data".into(), json!(data.label()));
    m
}
fn group_json(g: &Group) -> Value {
    json!({
        "template": g.template,
        "module": g.module,
        "count": g.count,
        "first": format_ts(g.first_ms),
        "last": format_ts(g.last_ms),
        "level": g.level.as_str(),
        "source": g.source,
        "example": g.example,
    })
}
// ---- list_log_files ----
fn list_log_files(_args: Args) -> Handler {
    async move { list_impl(&log::options().dir, &log::options().path, now_ms()) }.boxed()
}
fn list_impl(dir: &std::path::Path, current: &std::path::Path, now: u64) -> Result<Value, PxError> {
    let files = query::list_files(dir, current, now).map_err(io_error)?;
    let rows: Vec<Value> = files
        .iter()
        .map(|f| json!({ "name": f.name, "start": iso(f.start_ms), "end": iso(f.end_ms), "count": f.count, "bytes": f.bytes, "current": f.current }))
        .collect();
    Ok(json!({ "dir": dir.to_string_lossy(), "total": rows.len(), "files": rows }))
}
// ---- query_log ----
fn query_log(args: Args) -> Handler {
    async move {
        let (data, name) = live(str_arg(&args.params, "file"))?;
        query_impl(&data, &name, &args.params)
    }
    .boxed()
}
fn filter_from(params: &Map<String, Value>) -> Result<Filter, PxError> {
    Ok(Filter {
        from_ms: time_arg(params, "from")?,
        to_ms: time_arg(params, "to")?,
        min_level: level_arg(params, "min_level"),
        source: str_arg(params, "source").map(str::to_string),
        module: str_arg(params, "module").map(str::to_string),
        session: params.get("session").and_then(as_int),
        contains: str_arg(params, "contains").map(str::to_string),
    })
}
fn query_impl(data: &Data, name: &Option<String>, params: &Map<String, Value>) -> Result<Value, PxError> {
    let filter = filter_from(params)?;
    let cursor = params.get("cursor").and_then(as_int).and_then(|c| u64::try_from(c).ok()).unwrap_or(0);
    let page = query::page(data, &filter, cursor, limit_arg(params, DEFAULT_LIMIT, MAX_LIMIT)).map_err(io_error)?;
    let mut out = data_header(data, name);
    out.insert("count".into(), json!(page.records.len()));
    out.insert("next_cursor".into(), json!(page.next_cursor));
    out.insert("records".into(), Value::Array(page.records.iter().map(query::record_json).collect()));
    Ok(Value::Object(out))
}
// ---- log_summary ----
fn log_summary(args: Args) -> Handler {
    async move {
        let (data, name) = live(str_arg(&args.params, "file"))?;
        summary_impl(&data, &name)
    }
    .boxed()
}
fn summary_impl(data: &Data, name: &Option<String>) -> Result<Value, PxError> {
    let s = query::summarize(data).map_err(io_error)?;
    let mut out = data_header(data, name);
    out.insert("total".into(), json!(s.total));
    out.insert("by_level".into(), Value::Object(s.by_level.iter().map(|(l, n)| (l.to_string(), json!(n))).collect()));
    out.insert("by_source".into(), json!(s.by_source));
    out.insert("first".into(), iso(s.first_ms));
    out.insert("last".into(), iso(s.last_ms));
    out.insert("recent_problems".into(), Value::Array(s.recent.iter().map(query::record_json).collect()));
    Ok(Value::Object(out))
}
// ---- group_log_errors ----
fn group_log_errors(args: Args) -> Handler {
    async move {
        let (data, name) = live(str_arg(&args.params, "file"))?;
        group_impl(&data, &name, &args.params)
    }
    .boxed()
}
fn group_impl(data: &Data, name: &Option<String>, params: &Map<String, Value>) -> Result<Value, PxError> {
    let min = level_arg(params, "min_level").unwrap_or(Level::Warning);
    let groups = classify::group_data(data, min).map_err(io_error)?;
    let limit = limit_arg(params, DEFAULT_GROUPS, MAX_GROUPS);
    let mut out = data_header(data, name);
    out.insert("min_level".into(), json!(min.as_str()));
    out.insert("total".into(), json!(groups.len()));
    out.insert("records".into(), json!(groups.iter().map(|g| g.count).sum::<u64>()));
    out.insert("truncated".into(), json!(groups.len() > limit));
    out.insert("groups".into(), Value::Array(groups.iter().take(limit).map(group_json).collect()));
    Ok(Value::Object(out))
}
// ---- log_around ----
fn log_around(args: Args) -> Handler {
    async move {
        let (data, name) = live(str_arg(&args.params, "file"))?;
        around_impl(&data, &name, &args.params)
    }
    .boxed()
}
fn around_impl(data: &Data, name: &Option<String>, params: &Map<String, Value>) -> Result<Value, PxError> {
    let time = time_arg(params, "time")?;
    let session = params.get("session").and_then(as_int);
    let index = params.get("capture_index").and_then(as_int).and_then(|i| u64::try_from(i).ok());
    let secs = |key: &str, default: f64| (f64_arg(params, key).unwrap_or(default).clamp(0.0, MAX_AROUND_S) * 1000.0) as u64;
    let mut filter = Filter { min_level: level_arg(params, "min_level"), ..Default::default() };
    let mut out = data_header(data, name);
    match (time, index) {
        (Some(_), Some(_)) => return Err(PxError::invalid("give either time or capture_index, not both")),
        (None, None) => return Err(PxError::invalid("give time, or session and capture_index")),
        (Some(t), None) => {
            filter.from_ms = Some(t.saturating_sub(secs("before_s", 5.0)));
            filter.to_ms = Some(t.saturating_add(secs("after_s", 5.0)));
            out.insert("capture".into(), Value::Null);
        }
        (None, Some(index)) => {
            let session = session.ok_or_else(|| PxError::invalid("capture_index needs session"))?;
            let span = query::find_capture(data, session, index).map_err(io_error)?;
            let Some(started) = span.started_ms else {
                return Err(PxError::new(PxErrorCode::NoData, format!("this log has no capture {index} of session {session}")));
            };
            filter.from_ms = Some(started.saturating_sub(secs("before_s", 0.0)));
            // A capture without an end line is still running (or the log ends first).
            filter.to_ms = span.ended_ms.map(|e| e.saturating_add(secs("after_s", 0.0)));
            out.insert(
                "capture".into(),
                json!({ "session": session, "capture_index": index, "started": iso(span.started_ms), "ended": iso(span.ended_ms), "reason": span.reason }),
            );
        }
    }
    let limit = limit_arg(params, DEFAULT_AROUND_LIMIT, MAX_LIMIT);
    let w = query::window(data, &filter, limit).map_err(io_error)?;
    out.insert("window".into(), json!({ "from": iso(filter.from_ms), "to": iso(filter.to_ms) }));
    out.insert("total".into(), json!(w.total));
    out.insert("errors".into(), json!(w.errors));
    out.insert("warnings".into(), json!(w.warnings));
    out.insert("truncated".into(), json!(w.total as usize > w.records.len()));
    let records = w.records.iter().map(|r| {
        let mut v = query::record_json(r);
        if r.level <= Level::Warning {
            v["flagged"] = json!(true);
        }
        v
    });
    out.insert("records".into(), Value::Array(records.collect()));
    Ok(Value::Object(out))
}
// ---- compare_log_runs ----
fn compare_log_runs(args: Args) -> Handler {
    async move {
        let file = |key: &str| str_arg(&args.params, key).map(str::to_string);
        let (a, name_a) = live(file("file_a").as_deref())?;
        let (b, name_b) = live(file("file_b").as_deref())?;
        compare_impl(&a, &name_a, &b, &name_b, &args.params)
    }
    .boxed()
}
fn compare_impl(a: &Data, name_a: &Option<String>, b: &Data, name_b: &Option<String>, params: &Map<String, Value>) -> Result<Value, PxError> {
    let min = level_arg(params, "min_level").unwrap_or(Level::Warning);
    let limit = limit_arg(params, DEFAULT_GROUPS, MAX_GROUPS);
    let key = |g: &Group| (g.module.clone(), g.template.clone());
    let ga = classify::group_data(a, min).map_err(io_error)?;
    let gb = classify::group_data(b, min).map_err(io_error)?;
    let in_b: HashMap<_, &Group> = gb.iter().map(|g| (key(g), g)).collect();
    let in_a: HashMap<_, &Group> = ga.iter().map(|g| (key(g), g)).collect();
    let only_a: Vec<&Group> = ga.iter().filter(|g| !in_b.contains_key(&key(g))).collect();
    let only_b: Vec<&Group> = gb.iter().filter(|g| !in_a.contains_key(&key(g))).collect();
    let both: Vec<Value> = ga
        .iter()
        .filter_map(|g| in_b.get(&key(g)).map(|other| (g, other)))
        .map(|(g, other)| {
            let mut v = group_json(g);
            if let Some(o) = v.as_object_mut() {
                o.remove("count");
                o.insert("count_a".into(), json!(g.count));
                o.insert("count_b".into(), json!(other.count));
            }
            v
        })
        .collect();
    let list = |groups: &[&Group]| Value::Array(groups.iter().take(limit).map(|g| group_json(g)).collect());
    Ok(json!({
        "file_a": name_a,
        "file_b": name_b,
        "min_level": min.as_str(),
        "source_of_data": { "a": a.label(), "b": b.label() },
        "categories": { "a": ga.len(), "b": gb.len() },
        "only_in_a": { "total": only_a.len(), "truncated": only_a.len() > limit, "groups": list(&only_a) },
        "only_in_b": { "total": only_b.len(), "truncated": only_b.len() > limit, "groups": list(&only_b) },
        "in_both": { "total": both.len(), "truncated": both.len() > limit, "groups": both.iter().take(limit).collect::<Vec<_>>() },
    }))
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::log::{
        query::tests::{TempDir, rec, with},
        record::LogRecord,
    };
    use crate::mcp::tools::validate;
    fn obj(v: Value) -> Map<String, Value> {
        v.as_object().cloned().unwrap()
    }
    fn t(secs: u64) -> String {
        format_ts(1_700_000_000_000 + secs * 1000)
    }
    fn run(file: Vec<LogRecord>) -> Data {
        Data::Memory(file)
    }
    fn started(secs: u64, session: i64, index: u64) -> LogRecord {
        with(rec(secs, Level::Info, "app", Some("capture"), "capture started"), vec![("session", json!(session)), ("capture_index", json!(index))])
    }
    fn ended(secs: u64, session: i64, index: u64, reason: &str) -> LogRecord {
        with(
            rec(secs, Level::Info, "app", Some("capture"), "capture ended"),
            vec![("session", json!(session)), ("capture_index", json!(index)), ("reason", json!(reason))],
        )
    }
    fn msgs(v: &Value) -> Vec<&str> {
        v["records"].as_array().unwrap().iter().map(|r| r["msg"].as_str().unwrap()).collect()
    }
    fn demo_log() -> Vec<LogRecord> {
        vec![
            rec(0, Level::Info, "app", Some("start"), "started"),
            rec(10, Level::Info, "core", None, "before"),
            started(20, 1, 1),
            rec(25, Level::Warning, "core", None, "Slow read: 12 ms"),
            rec(28, Level::Error, "core", None, "Device lost 0x1f"),
            ended(30, 1, 1, "error"),
            rec(32, Level::Info, "core", None, "after"),
            rec(90, Level::Info, "core", None, "much later"),
            started(100, 1, 2),
        ]
    }
    #[test]
    fn query_returns_pages_and_the_source() {
        let data = run(demo_log());
        let name = Some("a.jsonl".to_string());
        let r = query_impl(&data, &name, &obj(json!({ "limit": 4 }))).unwrap();
        assert_eq!((r["count"].as_u64(), r["next_cursor"].as_u64(), r["source_of_data"].as_str()), (Some(4), Some(4), Some("memory")));
        assert_eq!(r["records"][2]["capture_index"], 1);
        let r = query_impl(&data, &name, &obj(json!({ "limit": 4, "cursor": 8 }))).unwrap();
        assert_eq!((r["count"].as_u64(), r["next_cursor"].clone()), (Some(1), Value::Null));
        let r = query_impl(&data, &name, &obj(json!({ "min_level": "warning", "source": "core", "contains": "SLOW" }))).unwrap();
        assert_eq!(msgs(&r), ["Slow read: 12 ms"]);
        let r = query_impl(&data, &name, &obj(json!({ "from": t(30), "to": t(32) }))).unwrap();
        assert_eq!(msgs(&r), ["capture ended", "after"]);
        let e = query_impl(&data, &name, &obj(json!({ "from": "yesterday" }))).unwrap_err();
        assert_eq!(e.code, PxErrorCode::InvalidRequest);
    }
    #[test]
    fn schemas_bound_the_limits() {
        let q = schema_query();
        assert!(validate(&q, &json!({ "limit": 1000 })).is_ok());
        assert!(validate(&q, &json!({ "limit": 1001 })).is_err());
        assert!(validate(&q, &json!({ "limit": 0 })).is_err());
        assert!(validate(&q, &json!({ "min_level": "loud" })).is_err());
        assert!(validate(&schema_around(), &json!({ "before_s": 61 })).is_err());
        assert!(validate(&schema_compare(), &json!({ "file_a": "a.jsonl" })).is_err());
        // The limits are also applied when a handler is called without the check.
        assert_eq!(limit_arg(&obj(json!({ "limit": 5000 })), 100, 1000), 1000);
    }
    #[test]
    fn summary_has_counts_and_the_latest_problems() {
        let r = summary_impl(&run(demo_log()), &None).unwrap();
        assert_eq!(r["total"], 9);
        assert_eq!(r["by_level"], json!({ "error": 1, "warning": 1, "info": 7, "debug": 0, "detail": 0 }));
        assert_eq!(r["by_source"], json!({ "app": 4, "core": 5 }));
        assert_eq!(msgs(&json!({ "records": r["recent_problems"] })), ["Device lost 0x1f", "Slow read: 12 ms"]);
        assert_eq!(r["first"], t(0));
    }
    #[test]
    fn group_log_errors_uses_the_level_and_the_limit() {
        let mut log = demo_log();
        log.push(rec(40, Level::Warning, "core", None, "Slow read: 99 ms"));
        log.push(rec(41, Level::Info, "core", None, "Slow read: 1 ms"));
        let r = group_impl(&run(log.clone()), &None, &obj(json!({}))).unwrap();
        assert_eq!((r["total"].as_u64(), r["records"].as_u64(), r["truncated"].as_bool()), (Some(2), Some(3), Some(false)));
        assert_eq!(r["groups"][0]["template"], "Slow read: <n> ms");
        assert_eq!(r["groups"][0]["count"], 2);
        assert_eq!(r["groups"][0]["first"], t(25));
        assert_eq!(r["groups"][0]["last"], t(40));
        assert_eq!(r["groups"][0]["example"], "Slow read: 12 ms");
        let r = group_impl(&run(log.clone()), &None, &obj(json!({ "min_level": "error" }))).unwrap();
        assert_eq!(r["total"], 1);
        let r = group_impl(&run(log), &None, &obj(json!({ "limit": 1 }))).unwrap();
        assert_eq!((r["groups"].as_array().unwrap().len(), r["truncated"].as_bool()), (1, Some(true)));
    }
    #[test]
    fn log_around_by_time() {
        let data = run(demo_log());
        let r = around_impl(&data, &None, &obj(json!({ "time": t(27), "before_s": 3, "after_s": 4 }))).unwrap();
        assert_eq!(msgs(&r), ["Slow read: 12 ms", "Device lost 0x1f", "capture ended"]);
        assert_eq!((r["errors"].as_u64(), r["warnings"].as_u64(), r["total"].as_u64()), (Some(1), Some(1), Some(3)));
        assert_eq!(r["records"][0]["flagged"], true);
        assert_eq!(r["records"][2].get("flagged"), None);
        assert_eq!(r["window"], json!({ "from": t(24), "to": t(31) }));
        // Defaults: 5 s on each side.
        let r = around_impl(&data, &None, &obj(json!({ "time": t(30) }))).unwrap();
        assert_eq!(msgs(&r), ["Slow read: 12 ms", "Device lost 0x1f", "capture ended", "after"]);
        // The window is capped at 60 s even if a larger value gets through.
        let r = around_impl(&data, &None, &obj(json!({ "time": t(95), "before_s": 500 }))).unwrap();
        assert_eq!(r["window"]["from"], t(35));
        // The limit cuts the records, not the counts.
        let r = around_impl(&data, &None, &obj(json!({ "time": t(27), "before_s": 3, "after_s": 4, "limit": 1 }))).unwrap();
        assert_eq!((r["records"].as_array().unwrap().len(), r["total"].as_u64(), r["truncated"].as_bool()), (1, Some(3), Some(true)));
    }
    #[test]
    fn log_around_by_capture_index() {
        let data = run(demo_log());
        let r = around_impl(&data, &None, &obj(json!({ "session": 1, "capture_index": 1 }))).unwrap();
        assert_eq!(msgs(&r), ["capture started", "Slow read: 12 ms", "Device lost 0x1f", "capture ended"]);
        assert_eq!(r["capture"], json!({ "session": 1, "capture_index": 1, "started": t(20), "ended": t(30), "reason": "error" }));
        assert_eq!((r["errors"].as_u64(), r["warnings"].as_u64()), (Some(1), Some(1)));
        // With margins.
        let r = around_impl(&data, &None, &obj(json!({ "session": 1, "capture_index": 1, "before_s": 10, "after_s": 2 }))).unwrap();
        assert_eq!(msgs(&r), ["before", "capture started", "Slow read: 12 ms", "Device lost 0x1f", "capture ended", "after"]);
        // A capture without an end runs to the end of the log.
        let r = around_impl(&data, &None, &obj(json!({ "session": 1, "capture_index": 2 }))).unwrap();
        assert_eq!(msgs(&r), ["capture started"]);
        assert_eq!(r["capture"]["ended"], Value::Null);
        // Errors.
        for bad in [json!({}), json!({ "capture_index": 1 }), json!({ "time": t(1), "session": 1, "capture_index": 1 }), json!({ "time": "soon" })] {
            assert_eq!(around_impl(&data, &None, &obj(bad)).unwrap_err().code, PxErrorCode::InvalidRequest);
        }
        let e = around_impl(&data, &None, &obj(json!({ "session": 1, "capture_index": 9 }))).unwrap_err();
        assert_eq!(e.code, PxErrorCode::NoData);
        assert_eq!(around_impl(&data, &None, &obj(json!({ "session": 2, "capture_index": 1 }))).unwrap_err().code, PxErrorCode::NoData);
    }
    #[test]
    fn compare_two_constructed_logs() {
        let dir = TempDir::new();
        let a = vec![
            rec(0, Level::Warning, "core", None, "Slow read: 10 ms"),
            rec(1, Level::Warning, "core", None, "Slow read: 20 ms"),
            rec(2, Level::Error, "sr", Some("dslogic"), "Open 0x10 failed"),
            rec(3, Level::Warning, "core", None, "Only in a 7"),
            rec(4, Level::Info, "core", None, "Not a problem"),
        ];
        let b = vec![
            rec(0, Level::Warning, "core", None, "Slow read: 5 ms"),
            rec(1, Level::Error, "core", None, "Only in b at \"/tmp/x.dsl\""),
            rec(2, Level::Error, "core", None, "Only in b at \"/tmp/y.dsl\""),
            rec(3, Level::Info, "core", None, "Only in a 7"),
        ];
        let pa = dir.write("a.jsonl", &a);
        let pb = dir.write("b.jsonl", &b);
        let r = compare_impl(&Data::File(pa), &Some("a.jsonl".into()), &Data::File(pb), &Some("b.jsonl".into()), &obj(json!({}))).unwrap();
        let templates = |k: &str| r[k]["groups"].as_array().unwrap().iter().map(|g| g["template"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(templates("only_in_a"), ["Open <hex> failed", "Only in a <n>"]);
        assert_eq!(templates("only_in_b"), ["Only in b at \"<path>\""]);
        assert_eq!(r["only_in_b"]["groups"][0]["count"], 2);
        let both = &r["in_both"]["groups"][0];
        assert_eq!((both["template"].as_str(), both["count_a"].as_u64(), both["count_b"].as_u64()), (Some("Slow read: <n> ms"), Some(2), Some(1)));
        assert_eq!(r["categories"], json!({ "a": 3, "b": 2 }));
        assert_eq!(r["only_in_a"]["total"], 2);
        // A lower bar brings the info line of b into the comparison.
        let a2 = Data::Memory(a.clone());
        let r = compare_impl(&a2, &None, &Data::Memory(b), &None, &obj(json!({ "min_level": "info" }))).unwrap();
        assert_eq!(r["only_in_a"]["groups"].as_array().unwrap().iter().filter(|g| g["template"] == "Not a problem").count(), 1);
        assert_eq!(r["in_both"]["total"], 2);
        let r = compare_impl(&a2, &None, &a2, &None, &obj(json!({}))).unwrap();
        assert_eq!((r["only_in_a"]["total"].as_u64(), r["only_in_b"]["total"].as_u64()), (Some(0), Some(0)));
    }
    #[test]
    fn list_reads_the_folder() {
        let dir = TempDir::new();
        let cur = dir.write("2026-01-01T00-00-00.jsonl", &demo_log());
        let r = list_impl(&dir.0, &cur, 1_700_000_500_000).unwrap();
        assert_eq!(r["total"], 1);
        let f = &r["files"][0];
        assert_eq!((f["count"].as_u64(), f["current"].as_bool()), (Some(9), Some(true)));
        assert_eq!(f["start"], t(0));
        assert_eq!(f["end"], format_ts(1_700_000_500_000));
    }
}
