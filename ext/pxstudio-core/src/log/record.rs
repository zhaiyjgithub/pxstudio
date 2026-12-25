//! One log entry and its line in a `.jsonl` file (design §3.2, §3.3).
//!
//! A line is one JSON object: the fixed fields `ts`, `level`, `source`,
//! `module`, `session`, `msg` in that order, then the extra fields flat on the
//! same level. An extra field that has a fixed field's name gets the prefix
//! `x_`. Nothing here does I/O.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

/// How serious an entry is; the numbers are xlog's levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    Error = 1,
    Warning = 2,
    Info = 3,
    Debug = 4,
    Detail = 5,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Error => "error",
            Level::Warning => "warning",
            Level::Info => "info",
            Level::Debug => "debug",
            Level::Detail => "detail",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "error" => Level::Error,
            "warning" => Level::Warning,
            "info" => Level::Info,
            "debug" => Level::Debug,
            "detail" => Level::Detail,
            _ => return None,
        })
    }

    /// From xlog's level number (1 to 5).
    pub fn from_xlog(level: i32) -> Option<Self> {
        Some(match level {
            1 => Level::Error,
            2 => Level::Warning,
            3 => Level::Info,
            4 => Level::Debug,
            5 => Level::Detail,
            _ => return None,
        })
    }
}

/// The names the fixed fields have in a line.
pub const FIXED_FIELDS: [&str; 6] = ["ts", "level", "source", "module", "session", "msg"];

#[derive(Debug, Clone, PartialEq)]
pub struct LogRecord {
    /// Milliseconds since the Unix epoch, UTC.
    pub ts_ms: u64,
    pub level: Level,
    /// `core`, `sr`, `decoder`, `ui`, `mcp` or `app`.
    pub source: String,
    /// The part of a core message before its first colon (`dslogic`).
    pub module: Option<String>,
    pub session: Option<i64>,
    pub msg: String,
    /// Extra fields, in the order they were given.
    pub fields: Vec<(String, Value)>,
}

impl LogRecord {
    pub fn new(level: Level, source: &str, module: Option<&str>, msg: impl Into<String>) -> Self {
        Self {
            ts_ms: now_ms(),
            level,
            source: source.to_string(),
            module: module.map(str::to_string),
            session: None,
            msg: msg.into(),
            fields: Vec::new(),
        }
    }

    /// Adds extra fields; a field named `session` with a whole number is the
    /// record's `session`.
    pub fn with_fields(mut self, fields: Vec<(String, Value)>) -> Self {
        for (key, value) in fields {
            if key == "session" {
                if let Some(id) = value.as_i64() {
                    self.session = Some(id);
                    continue;
                }
            }
            self.fields.push((key, value));
        }
        self
    }

    /// The line, without its newline.
    pub fn to_line(&self) -> String {
        let mut line = String::with_capacity(128 + self.msg.len());
        line.push_str("{\"ts\":\"");
        line.push_str(&format_ts(self.ts_ms));
        line.push_str("\",\"level\":\"");
        line.push_str(self.level.as_str());
        line.push_str("\",\"source\":");
        push_json(&mut line, &Value::String(self.source.clone()));
        line.push_str(",\"module\":");
        match &self.module {
            Some(m) => push_json(&mut line, &Value::String(m.clone())),
            None => line.push_str("null"),
        }
        line.push_str(",\"session\":");
        match self.session {
            Some(s) => line.push_str(&s.to_string()),
            None => line.push_str("null"),
        }
        line.push_str(",\"msg\":");
        push_json(&mut line, &Value::String(self.msg.clone()));
        for (key, value) in &self.fields {
            line.push(',');
            if FIXED_FIELDS.contains(&key.as_str()) {
                push_json(&mut line, &Value::String(format!("x_{key}")));
            } else {
                push_json(&mut line, &Value::String(key.clone()));
            }
            line.push(':');
            push_json(&mut line, value);
        }
        line.push('}');
        line
    }

    /// Reads a line; `None` when it is not a record (not JSON, cut short,
    /// no `ts`, `level` or `msg`).
    pub fn from_line(line: &str) -> Option<Self> {
        let Value::Object(mut map) = serde_json::from_str::<Value>(line).ok()? else {
            return None;
        };
        let ts_ms = parse_ts(map.remove("ts")?.as_str()?)?;
        let level = Level::parse(map.remove("level")?.as_str()?)?;
        let msg = match map.remove("msg")? {
            Value::String(s) => s,
            _ => return None,
        };
        let source = match map.remove("source") {
            Some(Value::String(s)) => s,
            _ => "app".to_string(),
        };
        let module = match map.remove("module") {
            Some(Value::String(s)) => Some(s),
            _ => None,
        };
        let session = map.remove("session").and_then(|v| v.as_i64());
        // serde_json keeps keys sorted, not in file order: extra fields come
        // back sorted by name.
        let fields = map.into_iter().collect();
        Some(Self { ts_ms, level, source, module, session, msg, fields })
    }
}

fn push_json(out: &mut String, value: &Value) {
    // Serialising a `Value` cannot fail.
    out.push_str(&serde_json::to_string(value).unwrap_or_else(|_| "null".into()));
}

/// The records in `text` (a file's content): lines that are not whole records
/// are skipped, which is how a line cut short by a crash is ignored.
pub fn parse_lines(text: &str) -> Vec<LogRecord> {
    text.lines().filter_map(LogRecord::from_line).collect()
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

// ---- time, without a time library ----

/// Days since 1970-01-01 to (year, month, day), proleptic Gregorian.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// (year, month, day) to days since 1970-01-01.
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if month > 2 { month - 3 } else { month + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `2026-12-23T11:27:05.123Z`.
pub fn format_ts(ms: u64) -> String {
    let (y, mo, d, h, mi, s) = split(ms);
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}.{:03}Z", ms % 1000)
}

/// `2026-12-23T11-27-05`: the log file's name without its extension (no
/// colons, which Windows does not allow).
pub fn file_stamp(ms: u64) -> String {
    let (y, mo, d, h, mi, s) = split(ms);
    format!("{y:04}-{mo:02}-{d:02}T{h:02}-{mi:02}-{s:02}")
}

fn split(ms: u64) -> (i64, u32, u32, u32, u32, u32) {
    let secs = ms / 1000;
    let (y, mo, d) = civil_from_days((secs / 86_400) as i64);
    let rest = secs % 86_400;
    (y, mo, d, (rest / 3600) as u32, (rest % 3600 / 60) as u32, (rest % 60) as u32)
}

/// Milliseconds since the epoch of `2026-12-23T11:27:05.123Z` (the
/// fraction is optional, so are its digits beyond three).
pub fn parse_ts(text: &str) -> Option<u64> {
    let b = text.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let num = |from: usize, to: usize| -> Option<u32> { text.get(from..to)?.parse().ok() };
    let (year, month, day) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (hour, minute, second) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let mut rest = &text[19..];
    let mut millis = 0u64;
    if let Some(fraction) = rest.strip_prefix('.') {
        let digits: String = fraction.chars().take_while(char::is_ascii_digit).collect();
        if digits.is_empty() {
            return None;
        }
        millis = format!("{:0<3}", &digits[..digits.len().min(3)]).parse().ok()?;
        rest = &fraction[digits.len()..];
    }
    if rest != "Z" {
        return None;
    }
    let days = days_from_civil(i64::from(year), month, day);
    let secs = days * 86_400 + i64::from(hour) * 3600 + i64::from(minute) * 60 + i64::from(second);
    u64::try_from(secs).ok().map(|s| s * 1000 + millis)
}

// ---- core lines ----

/// What a core line (`domain`, `message`) is: its `source`, its `module` and
/// the message without the module.
///
/// `domain` is xlog's (`sr` for libsigrok, `DSView` for the rest). The module
/// is the text before the first colon when that is made of lowercase letters,
/// underscores and spaces only (`dslogic: `, `lib_main: `). `source` is `sr`
/// for the domain `sr`, `decoder` for the `DSView` lines whose module starts
/// with `decoder` or `srd`, `core` for the others.
pub fn split_prefix(domain: &str, text: &str) -> (&'static str, Option<String>, String) {
    let text = text.trim_end_matches(['\n', '\r']);
    let (module, rest) = split_module(text);
    let source = if domain == "sr" {
        "sr"
    } else if module.as_deref().is_some_and(|m| m.starts_with("decoder") || m.starts_with("srd")) {
        "decoder"
    } else {
        "core"
    };
    (source, module, rest.to_string())
}

/// Longest module name taken.
const MODULE_MAX: usize = 40;

/// The module is one word before the first colon, the form of the core's
/// `LOG_PREFIX`es (`dslogic`, `lib_main`, `upstream-fx2lafw`, `input/csv`):
/// a lowercase letter, then lowercase letters, digits, `_`, `-` or `/`.
/// A prefix with a space (`got decoder info: 3`) is part of the message.
fn split_module(text: &str) -> (Option<String>, &str) {
    let bytes = text.as_bytes();
    if !bytes.first().is_some_and(|b| b.is_ascii_lowercase()) {
        return (None, text);
    }
    let end = bytes
        .iter()
        .position(|&b| !(b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'/')))
        .unwrap_or(bytes.len());
    if end > MODULE_MAX || bytes.get(end) != Some(&b':') {
        return (None, text);
    }
    (Some(text[..end].to_string()), text[end + 1..].trim_start())
}

/// A JSON object as extra fields.
pub fn fields_of(value: Value) -> Vec<(String, Value)> {
    match value {
        Value::Object(map) => map.into_iter().collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn record() -> LogRecord {
        LogRecord {
            ts_ms: 1_798_025_225_123, // 2026-12-23T11:27:05.123Z
            level: Level::Info,
            source: "sr".into(),
            module: Some("dslogic".into()),
            session: None,
            msg: "Found new DSLogic device count: 0".into(),
            fields: vec![],
        }
    }

    #[test]
    fn the_line_has_the_fixed_fields_in_order() {
        assert_eq!(
            record().to_line(),
            r#"{"ts":"2026-12-23T11:27:05.123Z","level":"info","source":"sr","module":"dslogic","session":null,"msg":"Found new DSLogic device count: 0"}"#
        );
    }

    #[test]
    fn a_line_reads_back() {
        let mut r = record();
        r.session = Some(3);
        r.module = None;
        r.msg = "quote \" back \\ newline \n tab \t unicode é 中 \u{1}".into();
        r.fields = vec![("ok".into(), json!(true)), ("ms".into(), json!(18)), ("tool".into(), json!("start_capture"))];
        let line = r.to_line();
        assert!(!line.contains('\n'));
        let back = LogRecord::from_line(&line).expect("parses");
        // Extra fields come back sorted by name.
        let mut want = r.clone();
        want.fields.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(back, want);
        // And every line is plain JSON.
        assert!(serde_json::from_str::<Value>(&line).unwrap().is_object());
    }

    #[test]
    fn an_extra_field_with_a_fixed_name_gets_a_prefix() {
        let r = record().with_fields(vec![
            ("msg".into(), json!("other")),
            ("level".into(), json!(9)),
            ("ts".into(), json!(1)),
            ("source".into(), json!("x")),
            ("module".into(), json!("y")),
            ("keep".into(), json!(1)),
        ]);
        let v: Value = serde_json::from_str(&r.to_line()).unwrap();
        assert_eq!(v["msg"], "Found new DSLogic device count: 0");
        assert_eq!(v["x_msg"], "other");
        assert_eq!(v["x_level"], 9);
        assert_eq!(v["x_ts"], 1);
        assert_eq!(v["x_source"], "x");
        assert_eq!(v["x_module"], "y");
        assert_eq!(v["keep"], 1);
        assert_eq!(v["level"], "info");
    }

    #[test]
    fn a_session_field_is_the_fixed_session() {
        let r = record().with_fields(vec![("session".into(), json!(7))]);
        assert_eq!(r.session, Some(7));
        assert!(r.fields.is_empty());
        assert!(r.to_line().contains("\"session\":7"));
        // A session that is not a number stays an extra field (as x_session).
        let r = record().with_fields(vec![("session".into(), json!("a"))]);
        assert_eq!(r.session, None);
        assert!(r.to_line().contains("\"x_session\":\"a\""));
    }

    #[test]
    fn broken_lines_are_not_records() {
        for line in [
            "",
            "not json",
            "[]",
            r#"{"ts":"2026-12-23T11:27:05.123Z","level":"info","source":"sr","mod"#,
            r#"{"msg":"dropped 3 records"}"#,
            r#"{"ts":"nope","level":"info","msg":"x"}"#,
            r#"{"ts":"2026-12-23T11:27:05.123Z","level":"loud","msg":"x"}"#,
        ] {
            assert!(LogRecord::from_line(line).is_none(), "{line:?}");
        }
    }

    #[test]
    fn ts_is_utc_with_milliseconds() {
        assert_eq!(format_ts(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(format_ts(1), "1970-01-01T00:00:00.001Z");
        assert_eq!(format_ts(1_798_025_225_123), "2026-12-23T11:27:05.123Z");
        // Leap years: 2024 has a 29 February, 2100 does not, 2000 does.
        assert_eq!(format_ts(1_709_164_800_000), "2024-02-29T00:00:00.000Z");
        assert_eq!(format_ts(4_107_542_400_000), "2100-03-01T00:00:00.000Z");
        assert_eq!(format_ts(951_782_400_000), "2000-02-29T00:00:00.000Z");
        // The end of a year and the start of the next.
        assert_eq!(format_ts(1_767_225_599_999), "2025-12-31T23:59:59.999Z");
        assert_eq!(format_ts(1_767_225_600_000), "2026-01-01T00:00:00.000Z");
    }

    #[test]
    fn ts_round_trips() {
        for ms in [0u64, 1, 999, 86_399_999, 951_782_400_000, 1_709_164_800_000, 1_767_225_599_999, 4_107_542_400_000, 7_258_118_399_999] {
            assert_eq!(parse_ts(&format_ts(ms)), Some(ms), "{ms}");
        }
        assert_eq!(parse_ts("2026-12-23T11:27:05Z"), Some(1_798_025_225_000));
        assert_eq!(parse_ts("2026-12-23T11:27:05.5Z"), Some(1_798_025_225_500));
        assert_eq!(parse_ts("2026-13-23T11:27:05Z"), None);
        assert_eq!(parse_ts("2026-12-23 11:27:05Z"), None);
        assert_eq!(parse_ts("2026-12-23T11:27:05+01:00"), None);
    }

    #[test]
    fn the_file_stamp_has_no_colon() {
        assert_eq!(file_stamp(1_798_025_225_123), "2026-12-23T11-27-05");
    }

    #[test]
    fn the_prefix_splits_into_source_and_module() {
        let split = |d, t| split_prefix(d, t);
        assert_eq!(split("sr", "dslogic: Found device"), ("sr", Some("dslogic".into()), "Found device".into()));
        assert_eq!(split("sr", "lib_main: ok"), ("sr", Some("lib_main".into()), "ok".into()));
        assert_eq!(split("DSView", "Set log level: 4"), ("core", None, "Set log level: 4".into()));
        assert_eq!(split("DSView", "no prefix at all"), ("core", None, "no prefix at all".into()));
        assert_eq!(split("DSView", "decoder_stack: start"), ("decoder", Some("decoder_stack".into()), "start".into()));
        assert_eq!(split("DSView", "srd: loaded"), ("decoder", Some("srd".into()), "loaded".into()));
        // The module is one word: a prefix with a space stays in the message.
        assert_eq!(split("sr", "usb device : open"), ("sr", None, "usb device : open".into()));
        assert_eq!(split("DSView", "got decoder info: 3"), ("core", None, "got decoder info: 3".into()));
        // Digits, dashes and slashes as in the core's LOG_PREFIXes.
        assert_eq!(split("sr", "upstream-fx2lafw: x"), ("sr", Some("upstream-fx2lafw".into()), "x".into()));
        assert_eq!(split("sr", "input/csv: x"), ("sr", Some("input/csv".into()), "x".into()));
        // Only the first segment; the rest keeps its colons.
        assert_eq!(split("sr", "a: b: c"), ("sr", Some("a".into()), "b: c".into()));
        // Capitals, digits and punctuation before the colon are no module.
        assert_eq!(split("sr", "Found new DSLogic device count: 0"), ("sr", None, "Found new DSLogic device count: 0".into()));
        assert_eq!(split("sr", "2dev: x"), ("sr", None, "2dev: x".into()));
        assert_eq!(split("sr", ": x"), ("sr", None, ": x".into()));
        assert_eq!(split("sr", " : x"), ("sr", None, " : x".into()));
        // A long sentence is no module.
        let long = "a_module_name_that_is_much_longer_than_forty_bytes: x";
        assert_eq!(split("sr", long), ("sr", None, long.into()));
        // The newline xlog's old callback adds goes.
        assert_eq!(split("sr", "dslogic: x\n"), ("sr", Some("dslogic".into()), "x".into()));
        assert_eq!(split("DSView", ""), ("core", None, String::new()));
    }

    #[test]
    fn partial_last_line_is_skipped() {
        let mut text = String::new();
        for i in 0..3 {
            let mut r = record();
            r.msg = format!("line {i}");
            text.push_str(&r.to_line());
            text.push('\n');
        }
        let whole = text.clone();
        text.push_str(&record().to_line()[..40]);
        let records = parse_lines(&text);
        assert_eq!(records.len(), 3);
        assert_eq!(records[2].msg, "line 2");
        assert_eq!(parse_lines(&whole).len(), 3);
        // A broken line in the middle is skipped too.
        let mixed = format!("{}\n{{\"ts\":\n{}\n", record().to_line(), record().to_line());
        assert_eq!(parse_lines(&mixed).len(), 2);
    }
}
