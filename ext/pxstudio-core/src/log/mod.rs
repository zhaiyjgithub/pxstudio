//! Structured logging (design §3): one `logs/<start time>.jsonl` file per
//! start of the app, one JSON object per line, and the last entries in
//! memory.
//!
//! Everything that happened goes through [`event`]: the core's own lines
//! ([`core_line`], from xlog), what the user does ([`log_op!`]), later the MCP
//! calls. A log call only takes short locks (no I/O): the file is written by
//! the thread in [`sink`], so it is safe from the core thread and from inside
//! a core callback.
//!
//! `PXSTUDIO_LOG_DIR` replaces the folder (tests).

pub mod capture;
pub mod classify;
pub mod query;
pub mod record;
pub mod ring;
pub mod sink;

use std::{
    path::PathBuf,
    sync::{
        OnceLock,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
};

use serde_json::{Value, json};

pub use record::{Level, LogRecord};
use ring::Ring;
use sink::{FileOut, Limits, Sink};

use crate::error::PxError;

/// What the core logs at the start: info, like PXTOOL.
const DEFAULT_LEVEL: u8 = 3;

struct Logger {
    /// xlog's level, 0 (nothing) to 5 (detail).
    level: AtomicU8,
    /// Whether records go to the file; the memory buffer takes them either way.
    save: AtomicBool,
    ring: Ring,
    /// `None` when the folder cannot be written.
    sink: Option<Sink>,
    dir: PathBuf,
}

static LOGGER: OnceLock<Logger> = OnceLock::new();

fn logger() -> &'static Logger {
    LOGGER.get_or_init(Logger::start)
}

/// Opens this start's log file and writes the first line. Call it once at
/// the start of the app; every log call does it too if it was not.
pub fn init() {
    logger();
}

/// The folder of the log files: `PXSTUDIO_LOG_DIR`, else `logs/` in the
/// app's user data folder.
pub fn dir() -> PathBuf {
    logger().dir.clone()
}

/// The user data folder's `logs/` (`com.pxlogic.pxstudio` is the app's id).
fn default_dir() -> PathBuf {
    const ID: &str = "com.pxlogic.pxstudio";
    let home = || std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    #[cfg(target_os = "macos")]
    let base = home().join("Library").join("Application Support");
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| home().join("AppData").join("Roaming"));
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(".local").join("share"));
    base.join(ID).join("logs")
}

/// Whether this process is the headless runner of `nsh test` (its executable
/// is `nsh-app-<name>-test`): its tests start a core and log like the app,
/// and must not fill (and, by the retention, empty) the user's logs folder.
pub(crate) fn is_test_runner() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.file_stem().map(|s| s.to_string_lossy().ends_with("-test")))
        .unwrap_or(false)
}

impl Logger {
    fn start() -> Self {
        let dir = std::env::var_os("PXSTUDIO_LOG_DIR").map(PathBuf::from).unwrap_or_else(|| {
            if is_test_runner() { std::env::temp_dir().join("pxstudio-test-logs") } else { default_dir() }
        });
        let header = LogRecord::new(Level::Info, "app", Some("start"), "PXStudio started").with_fields(vec![
            ("version".into(), json!(env!("CARGO_PKG_VERSION"))),
            ("core_version".into(), json!(env!("CARGO_PKG_VERSION"))),
            ("os".into(), json!(std::env::consts::OS)),
            ("arch".into(), json!(std::env::consts::ARCH)),
            ("pid".into(), json!(std::process::id())),
            ("log_dir".into(), json!(dir.to_string_lossy())),
        ]);
        let ring = Ring::new(ring::CAPACITY);
        ring.push(header.clone());
        let sink = match FileOut::create(&dir, header.ts_ms, Limits::default(), &header) {
            Ok(out) => Some(Sink::start(out, header)),
            Err(e) => {
                eprintln!("pxstudio: the log file cannot be created in {}: {e}", dir.display());
                None
            }
        };
        Self { level: AtomicU8::new(DEFAULT_LEVEL), save: AtomicBool::new(true), ring, sink, dir }
    }

    fn record(&self, record: LogRecord) {
        self.ring.push(record.clone());
        if self.save.load(Ordering::Relaxed) {
            if let Some(sink) = &self.sink {
                sink.push(record);
            }
        }
    }
}

/// Records one entry if `level` is within what is logged. `fields` are extra
/// fields; one named `session` (a number) is the record's session.
pub fn event(level: Level, source: &str, module: Option<&str>, msg: &str, fields: Vec<(String, Value)>) {
    let logger = logger();
    if level as u8 > logger.level.load(Ordering::Relaxed) {
        return;
    }
    logger.record(LogRecord::new(level, source, module, msg).with_fields(fields));
}

/// A line of the core's xlog (any thread, called with xlog's lock held, so
/// it only queues). `domain` is `sr` or `DSView`; the bytes need not be UTF-8.
pub fn core_line(level: i32, domain: &[u8], msg: &[u8]) {
    let Some(level) = Level::from_xlog(level) else { return };
    let domain = String::from_utf8_lossy(domain);
    let text = String::from_utf8_lossy(msg);
    let (source, module, msg) = record::split_prefix(&domain, &text);
    event(level, source, module.as_deref(), &msg, Vec::new());
}

/// An operation the user or a tool did: `ui`/`ops` at info, or at warning
/// with the error's code when it failed.
pub fn op(name: &str, error: Option<&PxError>, mut fields: Vec<(String, Value)>) {
    let level = match error {
        Some(e) => {
            fields.push(("error".into(), json!(e.code.name())));
            fields.push(("error_message".into(), json!(e.message)));
            Level::Warning
        }
        None => Level::Info,
    };
    fields.insert(0, ("ok".into(), json!(error.is_none())));
    event(level, "ui", Some("ops"), name, fields);
}

/// Logs an operation that has a side effect: `log_op!("open_device", result,
/// "id" => id)` where `result` is the operation's `Result` (kept as is).
#[macro_export]
macro_rules! log_op {
    ($name:expr, $result:expr $(, $key:literal => $value:expr)* $(,)?) => {
        $crate::log::op(
            $name,
            $result.as_ref().err(),
            vec![$(($key.to_string(), ::serde_json::json!($value))),*],
        )
    };
}

/// The log settings and the file they write.
#[derive(Debug, Clone)]
pub struct Options {
    /// 0 (nothing) to 5 (detail).
    pub level: i32,
    pub save_to_file: bool,
    /// This start's file; empty when none could be created.
    pub path: PathBuf,
    pub dir: PathBuf,
}

pub fn options() -> Options {
    let logger = logger();
    Options {
        level: i32::from(logger.level.load(Ordering::Relaxed)),
        save_to_file: logger.save.load(Ordering::Relaxed),
        path: logger.sink.as_ref().map(|s| s.path().to_path_buf()).unwrap_or_default(),
        dir: logger.dir.clone(),
    }
}

/// Sets what is logged (`level` 0 to 5, already checked) and whether it is
/// written to the file. The memory buffer follows the level, not the flag.
pub fn set_options(level: i32, save_to_file: bool) {
    let logger = logger();
    logger.level.store(level.clamp(0, 5) as u8, Ordering::Relaxed);
    logger.save.store(save_to_file, Ordering::Relaxed);
}

/// Empties this start's file and writes its first line again. Returns when
/// done.
pub fn clear_file() {
    if let Some(sink) = &logger().sink {
        sink.clear();
    }
}

/// Returns when everything logged so far is in the file.
pub fn flush() {
    if let Some(sink) = &logger().sink {
        sink.flush();
    }
}

/// The last entries, oldest first (at most [`ring::CAPACITY`]).
pub fn recent() -> Vec<LogRecord> {
    logger().ring.snapshot()
}
/// The newest record's `seq` (0 when none); one atomic load, so a poll
/// that finds nothing new costs nothing.
pub fn last_seq() -> u64 {
    logger().ring.last_seq()
}
/// The records with a `seq` above `after`, oldest first, with their `seq`
/// (at most [`ring::CAPACITY`]). `since(0)` is everything kept.
pub fn since(after: u64) -> Vec<(u64, LogRecord)> {
    logger().ring.since(after)
}
/// A message for the user (the core's `Message` events). Unlike [`event`] it
/// ignores the xlog level, so it never vanishes when the level is `None`.
/// Source `app`, module `message`.
pub fn notice(level: Level, text: &str) {
    logger().record(LogRecord::new(level, "app", Some("message"), text));
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notice_ignores_the_level_and_since_sees_it() {
        let before = last_seq();
        let saved = options();
        set_options(0, false);
        event(Level::Error, "app", None, "dropped by the level", Vec::new());
        assert_eq!(last_seq(), before);
        notice(Level::Warning, "a message for the user");
        set_options(saved.level, saved.save_to_file);
        let new = since(before);
        assert_eq!(new.len(), 1);
        let (seq, record) = &new[0];
        assert_eq!(*seq, before + 1);
        assert_eq!((record.source.as_str(), record.module.as_deref()), ("app", Some("message")));
        assert_eq!(record.level, Level::Warning);
        assert!(since(last_seq()).is_empty());
    }
}
