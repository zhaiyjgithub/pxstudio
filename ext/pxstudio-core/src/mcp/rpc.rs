//! JSON-RPC 2.0 and the MCP methods (design §4.2, §4.3). Pure over a tool
//! registry: no sockets here, so the server and the tests share it.
use std::{
    sync::{Arc, atomic::AtomicBool},
    time::Instant,
};

use serde_json::{Value, json};

use super::{
    audit::{self, Call},
    prompts,
    tools::{self, Tool},
};

/// The protocol version PXTOOL and PXStudio speak.
pub const PROTOCOL_VERSION: &str = "2025-03-26";

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;

/// What goes back over HTTP.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    /// Nothing to say (a notification): HTTP 204.
    NoContent,
    /// A JSON body with its HTTP status (200, or 400 for a body that is not
    /// a valid request).
    Json(u16, Value),
}

/// Handles one HTTP body against the registered tools.
pub fn handle_body(body: &[u8]) -> Reply {
    handle_body_with(tools::registry(), body)
}

/// [`handle_body`] against `tools`.
pub fn handle_body_with(tools: &[Tool], body: &[u8]) -> Reply {
    let value: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => return Reply::Json(400, error(Value::Null, PARSE_ERROR, "Parse error")),
    };
    match value {
        Value::Array(items) if items.is_empty() => Reply::Json(400, error(Value::Null, INVALID_REQUEST, "Empty batch")),
        Value::Array(items) => {
            let replies: Vec<Value> = items.into_iter().filter_map(|v| handle(tools, v)).collect();
            if replies.is_empty() { Reply::NoContent } else { Reply::Json(200, Value::Array(replies)) }
        }
        single => match handle(tools, single) {
            None => Reply::NoContent,
            Some(reply) => {
                let status = if reply["error"]["code"] == INVALID_REQUEST { 400 } else { 200 };
                Reply::Json(status, reply)
            }
        },
    }
}

/// One JSON-RPC message; `None` for a notification or a response (nothing
/// is sent back).
pub fn handle(tools: &[Tool], message: Value) -> Option<Value> {
    let Value::Object(object) = &message else {
        return Some(error(Value::Null, INVALID_REQUEST, "Invalid request"));
    };
    let id = object.get("id").cloned();
    let Some(method) = object.get("method").and_then(Value::as_str) else {
        // A response from the client, or a request without a method.
        if object.contains_key("result") || object.contains_key("error") {
            return None;
        }
        return Some(error(id.unwrap_or(Value::Null), INVALID_REQUEST, "Missing method"));
    };
    let Some(id) = id else {
        // A notification: `notifications/initialized` and the rest.
        return None;
    };
    let params = object.get("params");
    Some(match dispatch(tools, method, params) {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => error(id, code, &message),
    })
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn dispatch(tools: &[Tool], method: &str, params: Option<&Value>) -> Result<Value, (i64, String)> {
    match method {
        "initialize" => Ok(json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": { "tools": {}, "prompts": {} },
            "serverInfo": { "name": "pxstudio", "version": env!("CARGO_PKG_VERSION") },
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools::list(tools) })),
        "tools/call" => tools_call(tools, params),
        "prompts/list" => Ok(prompts::list()),
        "prompts/get" => prompts::get(params),
        _ => Err((METHOD_NOT_FOUND, format!("Method not found: {method}"))),
    }
}

/// `tools/call`: runs the tool and audits the call (name, arguments summary,
/// result, time) in one place.
fn tools_call(tools: &[Tool], params: Option<&Value>) -> Result<Value, (i64, String)> {
    let name = params
        .and_then(|p| p.get("name"))
        .and_then(Value::as_str)
        .ok_or((INVALID_PARAMS, "tools/call needs a tool name".to_string()))?;
    let arguments = params.and_then(|p| p.get("arguments"));
    Ok(run_tool_call(tools, name, arguments, Arc::new(AtomicBool::new(false))).result)
}
/// Runs and audits one tool call; `cancel` is set by the caller when the
/// client has gone (the streamed `wait_capture`).
pub fn run_tool_call(tools: &[Tool], name: &str, arguments: Option<&Value>, cancel: Arc<AtomicBool>) -> tools::Outcome {
    let started = Instant::now();
    let outcome = tools::call_cancellable(tools, name, arguments, cancel);
    audit::record(Call {
        tool: name,
        ok: outcome.error_code.is_none(),
        error_code: outcome.error_code,
        ms: started.elapsed().as_millis() as u64,
        args: arguments.unwrap_or(&Value::Null),
    });
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{error::PxError, mcp::tools::Args};
    use futures_util::{FutureExt, future::BoxFuture};

    fn schema() -> Value {
        json!({ "type": "object", "properties": { "n": { "type": "integer" } } })
    }
    fn handler(args: Args) -> BoxFuture<'static, Result<Value, PxError>> {
        async move { Ok(json!({ "n": args.params.get("n").cloned().unwrap_or(Value::Null) })) }.boxed()
    }
    fn registry() -> Vec<Tool> {
        vec![Tool { name: "t", description: "d", schema, session: false, handler }]
    }
    fn request(method: &str, params: Value) -> Value {
        json!({ "jsonrpc": "2.0", "id": 5, "method": method, "params": params })
    }
    fn result(r: Option<Value>) -> Value {
        r.expect("a reply")["result"].clone()
    }

    #[test]
    fn initialize_names_the_server_and_declares_tools_and_prompts() {
        let r = result(handle(&[], request("initialize", json!({}))));
        assert_eq!(r["protocolVersion"], "2025-03-26");
        assert_eq!(r["serverInfo"]["name"], "pxstudio");
        assert!(r["capabilities"]["tools"].is_object() && r["capabilities"]["prompts"].is_object());
    }

    #[test]
    fn ping_and_lists() {
        assert_eq!(result(handle(&[], request("ping", Value::Null))), json!({}));
        assert_eq!(result(handle(&[], request("tools/list", Value::Null))), json!({ "tools": [] }));
        assert_eq!(result(handle(&registry(), request("tools/list", Value::Null)))["tools"][0]["name"], "t");
        let e = handle(&[], request("prompts/get", json!({ "name": "x" }))).unwrap();
        assert_eq!(e["error"]["code"], INVALID_PARAMS);
    }
    #[test]
    fn prompts_list_and_get() {
        let list = result(handle(&[], request("prompts/list", Value::Null)));
        assert_eq!(list["prompts"].as_array().unwrap().len(), 3);
        let got = result(handle(&[], request("prompts/get", json!({ "name": "analyze_last_run_errors" }))));
        assert_eq!(got["messages"][0]["role"], "user");
        let e = handle(&[], request("prompts/get", json!({ "name": "check_protocol_errors", "arguments": {} }))).unwrap();
        assert_eq!(e["error"]["code"], INVALID_PARAMS);
        assert!(e["error"]["message"].as_str().unwrap().contains("analyzer_id"));
    }

    #[test]
    fn notifications_get_no_reply_and_the_id_is_echoed() {
        let note = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        assert_eq!(handle(&[], note), None);
        assert_eq!(handle(&[], json!({ "jsonrpc": "2.0", "id": 1, "result": {} })), None);
        let r = handle(&[], json!({ "jsonrpc": "2.0", "id": "abc", "method": "ping" })).unwrap();
        assert_eq!(r["id"], "abc");
    }

    #[test]
    fn unknown_method_and_bad_requests() {
        let r = handle(&[], request("nope", Value::Null)).unwrap();
        assert_eq!(r["error"]["code"], METHOD_NOT_FOUND);
        let r = handle(&[], json!(7)).unwrap();
        assert_eq!(r["error"]["code"], INVALID_REQUEST);
        let r = handle(&[], json!({ "jsonrpc": "2.0", "id": 2 })).unwrap();
        assert_eq!(r["error"]["code"], INVALID_REQUEST);
        assert_eq!(r["id"], 2);
    }

    #[test]
    fn bodies() {
        assert_eq!(handle_body_with(&[], b"{not json"), Reply::Json(400, error(Value::Null, PARSE_ERROR, "Parse error")));
        assert_eq!(handle_body_with(&[], br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#), Reply::NoContent);
        match handle_body_with(&[], br#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#) {
            Reply::Json(200, v) => assert_eq!(v["result"], json!({})),
            other => panic!("{other:?}"),
        }
        match handle_body_with(&[], b"[]") {
            Reply::Json(400, v) => assert_eq!(v["error"]["code"], INVALID_REQUEST),
            other => panic!("{other:?}"),
        }
        match handle_body_with(&[], br#"[{"jsonrpc":"2.0","id":1,"method":"ping"},{"jsonrpc":"2.0","method":"notifications/x"}]"#) {
            Reply::Json(200, Value::Array(a)) => assert_eq!(a.len(), 1),
            other => panic!("{other:?}"),
        }
        match handle_body_with(&[], b"3") {
            Reply::Json(400, v) => assert_eq!(v["error"]["code"], INVALID_REQUEST),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn tools_call_runs_validates_and_audits() {
        let t = registry();
        let r = result(handle(&t, request("tools/call", json!({ "name": "t", "arguments": { "n": 4 } }))));
        assert_eq!(r["isError"], false);
        assert_eq!(r["structuredContent"], json!({ "n": 4 }));
        let r = result(handle(&t, request("tools/call", json!({ "name": "t", "arguments": { "n": "x" } }))));
        assert_eq!(r["isError"], true);
        assert_eq!(r["structuredContent"]["code"], "invalidRequest");
        let r = result(handle(&t, request("tools/call", json!({ "name": "missing" }))));
        assert_eq!(r["isError"], true);
        let e = handle(&t, request("tools/call", json!({}))).unwrap();
        assert_eq!(e["error"]["code"], INVALID_PARAMS);
        let recent = audit::recent();
        let mine: Vec<_> = recent.iter().filter(|c| c.tool == "t" || c.tool == "missing").collect();
        assert!(mine.len() >= 3);
        // Newest first: the unknown tool, then the invalid call, then the success.
        assert_eq!((mine[0].tool.as_str(), mine[0].ok), ("missing", false));
        assert_eq!((mine[1].ok, mine[1].error_code.as_str()), (false, "invalidRequest"));
        assert!(mine[2].ok && mine[2].error_code.is_empty() && mine[2].args == r#"{"n":4}"#);
    }
}
