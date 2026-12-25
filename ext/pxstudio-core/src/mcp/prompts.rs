//! The preset instructions of `prompts/list` and `prompts/get` (design §6.9,
//! R10). Each is one `user` message that sends the AI to the analysis tools
//! first, then asks for a conclusion based on what they returned.
use serde_json::{Map, Value, json};
use super::rpc::INVALID_PARAMS;
struct Argument {
    name: &'static str,
    description: &'static str,
    required: bool,
}
struct Prompt {
    name: &'static str,
    description: &'static str,
    arguments: &'static [Argument],
    /// The message text for the arguments the caller gave.
    text: fn(&Map<String, Value>) -> String,
}
const PROMPTS: &[Prompt] = &[
    Prompt {
        name: "check_signal_quality",
        description: "Check the signal quality of the latest capture: frequency, duty cycle, glitches and jitter, with the places that look wrong shown in the UI.",
        arguments: &[Argument { name: "channels", description: "Channels to check, e.g. \"0,1,2\"; default: every enabled channel", required: false }],
        text: signal_quality,
    },
    Prompt {
        name: "check_protocol_errors",
        description: "Find the protocol errors of a decoder in the latest capture (error frames, NACKs, checksum errors) and show where they are.",
        arguments: &[Argument { name: "analyzer_id", description: "The decoder's analyzerId (list_analyzers with loaded: true shows them)", required: true }],
        text: protocol_errors,
    },
    Prompt {
        name: "analyze_last_run_errors",
        description: "Analyze the errors and warnings that PXStudio logged since it was last started, grouped by kind, with what happened around them.",
        arguments: &[],
        text: last_run_errors,
    },
];
fn given<'a>(args: &'a Map<String, Value>, name: &str) -> Option<&'a str> {
    args.get(name).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}
fn signal_quality(args: &Map<String, Value>) -> String {
    let scope = match given(args, "channels") {
        Some(c) => format!("channels {c}"),
        None => "every enabled channel".to_string(),
    };
    format!(
        "Check the signal quality of the latest capture in PXStudio, for {scope}.\n\
         1. Call get_capture_status. If there is no capture with data, say so and stop.\n\
         2. Call analyze_signal for the channels: frequency, period, duty cycle, pulse widths, edge count, the longest idle time.\n\
         3. Where the numbers look wrong (an unstable period, an odd duty cycle, a very short pulse), call find_glitches and find_jitter on that channel.\n\
         4. For each problem you found, call locate with its sample range so the user sees it in the UI.\n\
         Then summarize per channel: what is normal, what is wrong, where (time and sample index), and what you would check next. Base every statement on the tool results; do not guess at values the tools did not return."
    )
}
fn protocol_errors(args: &Map<String, Value>) -> String {
    let id = given(args, "analyzer_id").unwrap_or_default();
    format!(
        "Find the protocol errors of decoder {id} in the latest capture in PXStudio.\n\
         1. Call list_analyzers with loaded set to true and check that analyzerId {id} is there and has finished decoding.\n\
         2. Call analyze_protocol with analyzer_id {id}: the number of frames per kind, error frames, NACKs, checksum errors and the gaps between frames.\n\
         3. Call get_analyzer_results (analyzerId {id}) to read the annotations around the errors.\n\
         4. For each error call locate with its sample range so the user sees it in the UI.\n\
         Then summarize: how many frames and how many errors, which kinds, where the first ones are (time and sample index), and the likely causes. Base every statement on the tool results."
    )
}
fn last_run_errors(_args: &Map<String, Value>) -> String {
    "Analyze the errors and warnings PXStudio logged during its latest start.\n\
     1. Call list_log_files and take the current file (`current` is true) unless the user names another.\n\
     2. Call log_summary for it: the counts per level and source and the latest problems.\n\
     3. Call group_log_errors to see the kinds of problems, most frequent first.\n\
     4. For the most frequent or most serious groups, call log_around with the time of the first example, or with session and capture_index when it happened during a capture, to see what led up to it.\n\
     Then report: the main problems with how often they happened and when, what was going on around them, and what to do. Base every statement on the tool results."
        .to_string()
}
/// The `prompts/list` result.
pub fn list() -> Value {
    let prompts: Vec<Value> = PROMPTS
        .iter()
        .map(|p| {
            let arguments: Vec<Value> =
                p.arguments.iter().map(|a| json!({ "name": a.name, "description": a.description, "required": a.required })).collect();
            let mut v = json!({ "name": p.name, "description": p.description });
            if !arguments.is_empty() {
                v["arguments"] = Value::Array(arguments);
            }
            v
        })
        .collect();
    json!({ "prompts": prompts })
}
/// The `prompts/get` result for `params` (`name` and `arguments`, whose
/// values are strings), or a JSON-RPC error code and message.
pub fn get(params: Option<&Value>) -> Result<Value, (i64, String)> {
    let name = params.and_then(|p| p.get("name")).and_then(Value::as_str).unwrap_or_default();
    let prompt = PROMPTS.iter().find(|p| p.name == name).ok_or_else(|| (INVALID_PARAMS, format!("Unknown prompt: {name}")))?;
    let args = match params.and_then(|p| p.get("arguments")) {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(m)) => m.clone(),
        Some(_) => return Err((INVALID_PARAMS, "arguments must be an object".to_string())),
    };
    for a in prompt.arguments {
        if let Some(v) = args.get(a.name) {
            if !v.is_string() {
                return Err((INVALID_PARAMS, format!("Argument {} must be a string", a.name)));
            }
        }
        if a.required && given(&args, a.name).is_none() {
            return Err((INVALID_PARAMS, format!("Missing required argument: {}", a.name)));
        }
    }
    Ok(json!({
        "description": prompt.description,
        "messages": [{ "role": "user", "content": { "type": "text", "text": (prompt.text)(&args) } }],
    }))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn text(r: &Value) -> &str {
        r["messages"][0]["content"]["text"].as_str().unwrap()
    }
    #[test]
    fn the_list_has_three_prompts_with_their_arguments() {
        let l = list();
        let names: Vec<_> = l["prompts"].as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["check_signal_quality", "check_protocol_errors", "analyze_last_run_errors"]);
        assert_eq!(l["prompts"][0]["arguments"], json!([{ "name": "channels", "description": PROMPTS[0].arguments[0].description, "required": false }]));
        assert_eq!(l["prompts"][1]["arguments"][0]["required"], true);
        assert!(l["prompts"][2].get("arguments").is_none());
        assert!(l["prompts"].as_array().unwrap().iter().all(|p| p["description"].as_str().is_some_and(|d| !d.is_empty())));
    }
    #[test]
    fn get_returns_a_user_message_that_names_the_tools() {
        let r = get(Some(&json!({ "name": "check_signal_quality", "arguments": { "channels": "0,1" } }))).unwrap();
        assert_eq!(r["messages"][0]["role"], "user");
        assert_eq!(r["messages"][0]["content"]["type"], "text");
        let t = text(&r);
        assert!(t.contains("channels 0,1"));
        for tool in ["get_capture_status", "analyze_signal", "find_glitches", "find_jitter", "locate"] {
            assert!(t.contains(tool), "{tool}");
        }
        // Optional arguments may be missing.
        assert!(text(&get(Some(&json!({ "name": "check_signal_quality" }))).unwrap()).contains("every enabled channel"));
        let r = get(Some(&json!({ "name": "check_protocol_errors", "arguments": { "analyzer_id": "7" } }))).unwrap();
        for tool in ["list_analyzers", "analyze_protocol", "get_analyzer_results", "locate"] {
            assert!(text(&r).contains(tool), "{tool}");
        }
        assert!(text(&r).contains("analyzerId 7"));
        let r = get(Some(&json!({ "name": "analyze_last_run_errors" }))).unwrap();
        for tool in ["list_log_files", "log_summary", "group_log_errors", "log_around"] {
            assert!(text(&r).contains(tool), "{tool}");
        }
    }
    #[test]
    fn missing_or_bad_arguments_and_unknown_prompts_are_invalid_params() {
        for params in [
            json!({ "name": "check_protocol_errors" }),
            json!({ "name": "check_protocol_errors", "arguments": {} }),
            json!({ "name": "check_protocol_errors", "arguments": { "analyzer_id": "  " } }),
            json!({ "name": "check_protocol_errors", "arguments": { "analyzer_id": 7 } }),
            json!({ "name": "check_signal_quality", "arguments": [] }),
            json!({ "name": "check_signal_quality", "arguments": { "channels": 1 } }),
            json!({ "name": "nope" }),
            json!({}),
        ] {
            assert_eq!(get(Some(&params)).unwrap_err().0, INVALID_PARAMS, "{params}");
        }
        assert_eq!(get(None).unwrap_err().0, INVALID_PARAMS);
        assert!(get(Some(&json!({ "name": "check_protocol_errors" }))).unwrap_err().1.contains("analyzer_id"));
    }
}
