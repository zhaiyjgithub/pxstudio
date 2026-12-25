//! The tool registry and what every call goes through (design §4.3, §4.4,
//! §4.6): the schema check, the optional `session_id`, the handler, and the
//! mapping of its result or error to MCP's `tools/call` result.
//!
//! The tool groups register in [`all`]: the 17 PXTOOL-compatible tools
//! (`pxtool`, with their code in `capture`, `files` and `analyzers`).
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, OnceLock, atomic::AtomicBool},
};

use futures_util::{FutureExt, future::BoxFuture};
use serde_json::{Map, Value, json};

use crate::{
    api,
    error::{PxError, PxErrorCode},
    model::SessionInfo,
};

use super::audit::{self, Level};
pub mod analysis;
pub mod analyzers;
pub mod capture;
pub mod data;
pub mod files;
pub mod logs;
pub mod paths;
pub mod pxtool;
pub mod schemas;
pub mod util;
pub mod decode;
pub mod device;
pub mod sessions;
pub mod shape;
pub mod trigger;
pub mod view;

/// What a handler gets: the validated arguments (an object) and the session
/// the call is for, already active.
pub struct Args {
    pub params: Map<String, Value>,
    /// The `session_id` the caller passed, if any.
    pub session_id: Option<i32>,
    /// Set when the client has left; a handler that waits ends then.
    pub cancel: Arc<AtomicBool>,
}

/// One tool.
pub struct Tool {
    pub name: &'static str,
    pub description: &'static str,
    /// The `inputSchema`.
    pub schema: fn() -> Value,
    /// Whether the tool takes the optional `session_id` (switching to that
    /// session first, as a click on its tab would).
    pub session: bool,
    pub handler: fn(Args) -> BoxFuture<'static, Result<Value, PxError>>,
}

/// The tools of every group.
fn all() -> Vec<Tool> {
    let mut tools = pxtool::tools();
    for group in [device::tools, trigger::tools, sessions::tools, view::tools, decode::tools, logs::tools, data::tools, analysis::tools] {
        tools.extend(group());
    }
    tools
}

/// The registry, built once.
pub fn registry() -> &'static [Tool] {
    static TOOLS: OnceLock<Vec<Tool>> = OnceLock::new();
    TOOLS.get_or_init(all)
}

/// The `tools/list` entries.
pub fn list(tools: &[Tool]) -> Vec<Value> {
    tools
        .iter()
        .map(|t| json!({ "name": t.name, "description": t.description, "inputSchema": (t.schema)() }))
        .collect()
}

// ---- schema check ----

/// Checks `value` against `schema`: `type`, `required`, `enum`, `minimum`,
/// `maximum`, `items` and `properties`; other keywords are ignored. The error
/// names the failing path (`/args/limit: expected integer`).
pub fn validate(schema: &Value, value: &Value) -> Result<(), String> {
    check(schema, value, "")
}

fn check(schema: &Value, value: &Value, path: &str) -> Result<(), String> {
    let at = |m: String| format!("{}: {m}", if path.is_empty() { "/" } else { path });
    if let Some(ty) = schema.get("type") {
        let ok = match ty {
            Value::String(t) => is_type(t, value),
            Value::Array(ts) => ts.iter().filter_map(Value::as_str).any(|t| is_type(t, value)),
            _ => true,
        };
        if !ok {
            let want = match ty {
                Value::String(t) => t.clone(),
                Value::Array(ts) => ts.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" or "),
                _ => String::new(),
            };
            return Err(at(format!("expected {want}")));
        }
    }
    if let Some(Value::Array(options)) = schema.get("enum") {
        if !options.contains(value) {
            let list: Vec<String> = options.iter().map(Value::to_string).collect();
            return Err(at(format!("expected one of {}", list.join(", "))));
        }
    }
    if let Some(n) = value.as_f64().filter(|_| value.is_number()) {
        if let Some(min) = schema.get("minimum").and_then(Value::as_f64) {
            if n < min {
                return Err(at(format!("must be at least {min}")));
            }
        }
        if let Some(max) = schema.get("maximum").and_then(Value::as_f64) {
            if n > max {
                return Err(at(format!("must be at most {max}")));
            }
        }
    }
    if let Value::Object(object) = value {
        if let Some(Value::Array(required)) = schema.get("required") {
            for key in required.iter().filter_map(Value::as_str) {
                if !object.contains_key(key) {
                    return Err(at(format!("missing required property {key}")));
                }
            }
        }
        if let Some(Value::Object(properties)) = schema.get("properties") {
            for (key, sub) in properties {
                if let Some(v) = object.get(key) {
                    check(sub, v, &format!("{path}/{key}"))?;
                }
            }
        }
    }
    if let (Value::Array(items), Some(sub)) = (value, schema.get("items")) {
        for (i, v) in items.iter().enumerate() {
            check(sub, v, &format!("{path}/{i}"))?;
        }
    }
    Ok(())
}

fn is_type(ty: &str, value: &Value) -> bool {
    match ty {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        "number" => value.is_number(),
        "integer" => value.is_i64() || value.is_u64() || value.as_f64().is_some_and(|f| f.fract() == 0.0 && f.is_finite()),
        _ => true,
    }
}

// ---- sessions ----

/// What a call's `session_id` asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionPlan {
    /// Use the active session.
    Keep,
    /// Make this session the active one first.
    Activate(i32),
}

/// Decides what `requested` means against the open sessions: none or the
/// active one keeps the session; another one is to be activated; an id that
/// is not open is `invalidRequest`.
pub fn plan_session(sessions: &[SessionInfo], requested: Option<i32>) -> Result<SessionPlan, PxError> {
    let Some(id) = requested else { return Ok(SessionPlan::Keep) };
    match sessions.iter().find(|s| s.id == id) {
        None => Err(PxError::invalid(format!("no session has id {id}"))),
        Some(s) if s.active => Ok(SessionPlan::Keep),
        Some(_) => Ok(SessionPlan::Activate(id)),
    }
}

/// Applies the session choice: activates the requested session (the one
/// that leaves stops its capture, the UI follows) and notes it.
async fn select_session(requested: Option<i32>) -> Result<(), PxError> {
    if requested.is_none() {
        return Ok(());
    }
    let sessions = api::sessions().await?;
    if let SessionPlan::Activate(id) = plan_session(&sessions, requested)? {
        audit::note(Level::Info, &format!("mcp call switches to session {id}"));
        api::activate_session(id).await?;
    }
    Ok(())
}

// ---- calling ----

/// A `tools/call` result and how it ended (for the audit).
pub struct Outcome {
    pub result: Value,
    pub error_code: Option<&'static str>,
}

/// The `tools/call` result of an error.
pub fn error_result(e: &PxError) -> Value {
    json!({
        "content": [{ "type": "text", "text": format!("{}: {}", e.code.name(), e.message) }],
        "structuredContent": { "code": e.code.name(), "message": e.message },
        "isError": true,
    })
}

fn success_result(mut v: Value) -> Value {
    // A handler can split the text from the structured part (`util::with_text`).
    if let Some(text) = v.as_object_mut().and_then(|o| o.remove(util::TEXT_KEY)) {
        return json!({ "content": [{ "type": "text", "text": text.to_string() }], "structuredContent": v, "isError": false });
    }
    let mut result = json!({ "content": [{ "type": "text", "text": v.to_string() }], "isError": false });
    if v.is_object() {
        result["structuredContent"] = v;
    }
    result
}

fn failure(e: PxError) -> Outcome {
    Outcome { result: error_result(&e), error_code: Some(e.code.name()) }
}

/// Runs tool `name` with `arguments` (absent or null means none): finds it,
/// checks the arguments against its schema, selects the session, runs the
/// handler. Blocks the calling thread until it finishes.
pub fn call(tools: &[Tool], name: &str, arguments: Option<&Value>) -> Outcome {
    call_cancellable(tools, name, arguments, Arc::new(AtomicBool::new(false)))
}
/// [`call`] with a flag the caller sets when the client has gone away.
pub fn call_cancellable(tools: &[Tool], name: &str, arguments: Option<&Value>, cancel: Arc<AtomicBool>) -> Outcome {
    let Some(tool) = tools.iter().find(|t| t.name == name) else {
        return failure(PxError::invalid(format!("Unknown tool: {name}")));
    };
    let arguments = match arguments {
        None | Some(Value::Null) => Value::Object(Map::new()),
        Some(v) => v.clone(),
    };
    let Value::Object(params) = &arguments else {
        return failure(PxError::invalid("arguments must be an object"));
    };
    if let Err(message) = validate(&(tool.schema)(), &arguments) {
        return failure(PxError::invalid(message));
    }
    let session_id = match params.get("session_id") {
        Some(v) if tool.session => match v.as_i64().and_then(|i| i32::try_from(i).ok()) {
            Some(id) => Some(id),
            None => return failure(PxError::invalid("/session_id: expected integer")),
        },
        _ => None,
    };
    let params = params.clone();
    let run = async move {
        select_session(session_id).await?;
        (tool.handler)(Args { params, session_id, cancel }).await
    };
    match catch_unwind(AssertUnwindSafe(|| futures_executor::block_on(AssertUnwindSafe(run).catch_unwind()))) {
        Ok(Ok(Ok(value))) => Outcome { result: success_result(value), error_code: None },
        Ok(Ok(Err(e))) => failure(e),
        _ => failure(PxError::new(PxErrorCode::InternalError, "the tool failed unexpectedly")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(id: i32, active: bool) -> SessionInfo {
        SessionInfo { id, active, ..Default::default() }
    }

    #[test]
    fn type_rule() {
        let s = |t: &str| json!({ "type": t });
        assert!(validate(&s("string"), &json!("a")).is_ok());
        assert!(validate(&s("string"), &json!(1)).unwrap_err().contains("expected string"));
        assert!(validate(&s("integer"), &json!(3)).is_ok());
        assert!(validate(&s("integer"), &json!(3.0)).is_ok());
        assert!(validate(&s("integer"), &json!(3.5)).is_err());
        assert!(validate(&s("number"), &json!(3.5)).is_ok());
        assert!(validate(&s("number"), &json!("3")).is_err());
        assert!(validate(&s("boolean"), &json!(true)).is_ok());
        assert!(validate(&s("boolean"), &json!(0)).is_err());
        assert!(validate(&s("object"), &json!({})).is_ok());
        assert!(validate(&s("object"), &json!([])).is_err());
        assert!(validate(&s("array"), &json!([])).is_ok());
        assert!(validate(&s("null"), &Value::Null).is_ok());
        let either = json!({ "type": ["string", "null"] });
        assert!(validate(&either, &Value::Null).is_ok());
        assert!(validate(&either, &json!(1)).unwrap_err().contains("string or null"));
    }

    #[test]
    fn required_rule() {
        let schema = json!({ "type": "object", "required": ["a", "b"] });
        assert!(validate(&schema, &json!({ "a": 1, "b": 2 })).is_ok());
        let e = validate(&schema, &json!({ "a": 1 })).unwrap_err();
        assert!(e.contains("missing required property b"), "{e}");
    }

    #[test]
    fn enum_rule() {
        let schema = json!({ "enum": ["rising", "falling"] });
        assert!(validate(&schema, &json!("rising")).is_ok());
        assert!(validate(&schema, &json!("both")).unwrap_err().contains("expected one of"));
        assert!(validate(&json!({ "enum": [1, 2] }), &json!(3)).is_err());
    }

    #[test]
    fn minimum_and_maximum_rules() {
        let schema = json!({ "type": "integer", "minimum": 1, "maximum": 10 });
        assert!(validate(&schema, &json!(1)).is_ok());
        assert!(validate(&schema, &json!(10)).is_ok());
        assert!(validate(&schema, &json!(0)).unwrap_err().contains("at least"));
        assert!(validate(&schema, &json!(11)).unwrap_err().contains("at most"));
        // Not a number: the bounds do not apply.
        assert!(validate(&json!({ "minimum": 1 }), &json!("x")).is_ok());
    }

    #[test]
    fn items_rule() {
        let schema = json!({ "type": "array", "items": { "type": "integer" } });
        assert!(validate(&schema, &json!([1, 2, 3])).is_ok());
        assert!(validate(&schema, &json!([])).is_ok());
        let e = validate(&schema, &json!([1, "x"])).unwrap_err();
        assert_eq!(e, "/1: expected integer");
    }

    #[test]
    fn properties_rule_and_paths() {
        let schema = json!({
            "type": "object",
            "properties": {
                "limit": { "type": "integer", "minimum": 1 },
                "channels": { "type": "array", "items": { "type": "string" } }
            }
        });
        assert!(validate(&schema, &json!({})).is_ok());
        assert!(validate(&schema, &json!({ "limit": 5, "extra": true })).is_ok());
        assert_eq!(validate(&schema, &json!({ "limit": 0 })).unwrap_err(), "/limit: must be at least 1");
        assert_eq!(validate(&schema, &json!({ "channels": ["a", 2] })).unwrap_err(), "/channels/1: expected string");
        assert_eq!(validate(&schema, &json!(1)).unwrap_err(), "/: expected object");
    }

    #[test]
    fn session_choice() {
        let sessions = [session(1, true), session(2, false)];
        assert_eq!(plan_session(&sessions, None).unwrap(), SessionPlan::Keep);
        assert_eq!(plan_session(&sessions, Some(1)).unwrap(), SessionPlan::Keep);
        assert_eq!(plan_session(&sessions, Some(2)).unwrap(), SessionPlan::Activate(2));
        let e = plan_session(&sessions, Some(9)).unwrap_err();
        assert_eq!(e.code, PxErrorCode::InvalidRequest);
        assert_eq!(plan_session(&[], Some(1)).unwrap_err().code, PxErrorCode::InvalidRequest);
    }

    fn echo_schema() -> Value {
        json!({ "type": "object", "required": ["n"], "properties": { "n": { "type": "integer", "minimum": 0 } } })
    }
    fn echo(args: Args) -> BoxFuture<'static, Result<Value, PxError>> {
        async move {
            let n = args.params["n"].as_i64().unwrap();
            if n == 7 {
                return Err(PxError::new(PxErrorCode::NoData, "seven"));
            }
            if n == 8 {
                panic!("boom");
            }
            Ok(json!({ "n": n }))
        }
        .boxed()
    }
    fn tools() -> Vec<Tool> {
        vec![Tool { name: "echo", description: "", schema: echo_schema, session: false, handler: echo }]
    }

    #[test]
    fn call_maps_results_and_errors() {
        let t = tools();
        let ok = call(&t, "echo", Some(&json!({ "n": 3 })));
        assert_eq!(ok.error_code, None);
        assert_eq!(ok.result["isError"], false);
        assert_eq!(ok.result["structuredContent"], json!({ "n": 3 }));
        assert_eq!(ok.result["content"][0]["text"], r#"{"n":3}"#);

        let bad = call(&t, "echo", Some(&json!({ "n": 7 })));
        assert_eq!(bad.error_code, Some("noData"));
        assert_eq!(bad.result["isError"], true);
        assert_eq!(bad.result["structuredContent"], json!({ "code": "noData", "message": "seven" }));
        assert_eq!(bad.result["content"][0]["text"], "noData: seven");

        let invalid = call(&t, "echo", Some(&json!({ "n": -1 })));
        assert_eq!(invalid.error_code, Some("invalidRequest"));
        let missing = call(&t, "echo", None);
        assert_eq!(missing.error_code, Some("invalidRequest"));
        let not_object = call(&t, "echo", Some(&json!([1])));
        assert_eq!(not_object.error_code, Some("invalidRequest"));
        let unknown = call(&t, "nope", None);
        assert_eq!(unknown.error_code, Some("invalidRequest"));
        let panicked = call(&t, "echo", Some(&json!({ "n": 8 })));
        assert_eq!(panicked.error_code, Some("internalError"));
    }

    #[test]
    fn list_has_name_description_and_schema() {
        let l = list(&tools());
        assert_eq!(l.len(), 1);
        assert_eq!(l[0]["name"], "echo");
        assert_eq!(l[0]["inputSchema"], echo_schema());
        assert!(list(&[]).is_empty());
    }
}
