//! Small helpers the tool groups share: reading arguments, the "a device
//! is open" check and the result convention for tools that return a bare
//! array (PXTOOL's shape).
use serde_json::{Map, Value, json};
use crate::{
    api,
    error::{PxError, PxErrorCode},
    model::{CaptureState, CurrentDevice},
};
/// The key under which a handler hands [`super::call`] the value that goes
/// to `content[0].text` while the rest of the object becomes
/// `structuredContent`. PXTOOL returns some results as a bare array, which
/// cannot be `structuredContent`.
pub const TEXT_KEY: &str = "$text";
/// A result whose text is `text` (an array, as PXTOOL sends it) and whose
/// `structuredContent` is `meta` (an object).
pub fn with_text(text: Value, meta: Value) -> Value {
    let mut object = match meta {
        Value::Object(o) => o,
        _ => Map::new(),
    };
    object.insert(TEXT_KEY.to_string(), text);
    Value::Object(object)
}
/// An integer argument: JSON numbers such as `3` and `3.0` both count.
pub fn as_int(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_f64().filter(|f| f.is_finite() && f.fract() == 0.0 && f.abs() < 9.0e15).map(|f| f as i64))
}
pub fn str_arg<'a>(params: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    params.get(key).and_then(Value::as_str)
}
pub fn bool_arg(params: &Map<String, Value>, key: &str) -> Option<bool> {
    params.get(key).and_then(Value::as_bool)
}
pub fn f64_arg(params: &Map<String, Value>, key: &str) -> Option<f64> {
    params.get(key).and_then(Value::as_f64)
}
/// A list of integers, e.g. channel indices (absent: empty).
pub fn int_list(params: &Map<String, Value>, key: &str) -> Result<Vec<i32>, PxError> {
    let Some(Value::Array(items)) = params.get(key) else { return Ok(Vec::new()) };
    items
        .iter()
        .map(|v| {
            as_int(v)
                .and_then(|i| i32::try_from(i).ok())
                .ok_or_else(|| PxError::invalid(format!("/{key}: expected integers")))
        })
        .collect()
}
/// The open device, or `missingDevice`.
pub async fn require_device() -> Result<CurrentDevice, PxError> {
    api::current_device()
        .await?
        .ok_or_else(|| PxError::new(PxErrorCode::MissingDevice, "no device is open; pass deviceId to start_capture"))
}
/// PXTOOL's `CaptureState` number (the same values as `pv::api::CaptureState`).
pub fn state_code(state: CaptureState) -> i32 {
    match state {
        CaptureState::Empty => 0,
        CaptureState::Starting => 1,
        CaptureState::Recording => 2,
        CaptureState::Stopping => 3,
        CaptureState::Stopped => 4,
        CaptureState::Paused => 5,
        CaptureState::Error => 6,
    }
}
pub fn state_name(state: CaptureState) -> &'static str {
    match state {
        CaptureState::Empty => "empty",
        CaptureState::Starting => "starting",
        CaptureState::Recording => "recording",
        CaptureState::Stopping => "stopping",
        CaptureState::Stopped => "stopped",
        CaptureState::Paused => "paused",
        CaptureState::Error => "error",
    }
}
/// The active session's id.
pub async fn active_session_id() -> Result<Option<i32>, PxError> {
    Ok(api::sessions().await?.into_iter().find(|s| s.active).map(|s| s.id))
}
/// `{ "state": .., "state_name": .., .. }` of the capture, for results.
pub fn status_json(s: &crate::model::CaptureStatus) -> Value {
    json!({
        "state": state_code(s.state),
        "state_name": state_name(s.state),
        "progress": s.progress,
        "triggered": s.triggered,
        "have_data": s.have_data,
        "samples": s.samples,
        "sample_rate": s.sample_rate,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn integers_accept_whole_floats() {
        assert_eq!(as_int(&json!(3)), Some(3));
        assert_eq!(as_int(&json!(3.0)), Some(3));
        assert_eq!(as_int(&json!(3.5)), None);
        assert_eq!(as_int(&json!("3")), None);
    }
    #[test]
    fn int_lists() {
        let p = json!({ "a": [1, 2.0, 3], "b": [1, "x"], "c": [4294967296i64] });
        let p = p.as_object().unwrap();
        assert_eq!(int_list(p, "a").unwrap(), vec![1, 2, 3]);
        assert_eq!(int_list(p, "missing").unwrap(), Vec::<i32>::new());
        assert!(int_list(p, "b").is_err());
        assert!(int_list(p, "c").is_err());
    }
    #[test]
    fn text_and_meta() {
        let v = with_text(json!([1, 2]), json!({ "total": 2 }));
        assert_eq!(v[TEXT_KEY], json!([1, 2]));
        assert_eq!(v["total"], 2);
    }
}
