//! Reading the log back (design §6.8): the `.jsonl` files of the logs folder
//! or, when saving to the file is off, the memory buffer; filters, paging
//! with a cursor, the summary and the list of files.
//!
//! A file's cursor is a byte offset (of the line after the last one
//! returned). The memory buffer's cursor is an index into the buffer as it is
//! at the call, so it can shift when old entries drop out between two pages.
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    fs::File,
    io::{self, BufRead, BufReader, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};
use serde_json::Value;
use super::record::{Level, LogRecord};
use crate::error::PxError;
/// Rows a page has when the caller does not say.
pub const DEFAULT_LIMIT: usize = 100;
/// The most rows a page can have.
pub const MAX_LIMIT: usize = 1000;
/// How many of the latest errors and warnings a summary lists.
pub const SUMMARY_RECENT: usize = 20;
/// What a record must match to be returned.
#[derive(Debug, Clone, Default)]
pub struct Filter {
    /// Milliseconds since the epoch, both ends included.
    pub from_ms: Option<u64>,
    pub to_ms: Option<u64>,
    /// At least this serious.
    pub min_level: Option<Level>,
    pub source: Option<String>,
    pub module: Option<String>,
    pub session: Option<i64>,
    /// Text in the message or in a text field, any case.
    pub contains: Option<String>,
}
impl Filter {
    pub fn matches(&self, r: &LogRecord) -> bool {
        if self.from_ms.is_some_and(|t| r.ts_ms < t) || self.to_ms.is_some_and(|t| r.ts_ms > t) {
            return false;
        }
        if self.min_level.is_some_and(|l| r.level > l) {
            return false;
        }
        if self.source.as_deref().is_some_and(|s| r.source != s) {
            return false;
        }
        if self.module.as_deref().is_some_and(|m| r.module.as_deref() != Some(m)) {
            return false;
        }
        if self.session.is_some_and(|s| r.session != Some(s)) {
            return false;
        }
        if let Some(needle) = &self.contains {
            let needle = needle.to_lowercase();
            let in_fields = r.fields.iter().any(|(_, v)| v.as_str().is_some_and(|s| s.to_lowercase().contains(&needle)));
            if !in_fields && !r.msg.to_lowercase().contains(&needle) {
                return false;
            }
        }
        true
    }
}
/// Where records are read from.
#[derive(Debug, Clone)]
pub enum Data {
    File(PathBuf),
    /// The memory buffer's records, oldest first.
    Memory(Vec<LogRecord>),
}
impl Data {
    /// `source_of_data` in results.
    pub fn label(&self) -> &'static str {
        match self {
            Data::File(_) => "file",
            Data::Memory(_) => "memory",
        }
    }
    /// Calls `visit(cursor_after, record)` for each record from `start` on
    /// (a byte offset of a file, an index of the memory buffer) until it
    /// returns `false`. Lines that are not whole records, such as a last
    /// line cut by a crash, are skipped.
    pub fn scan(&self, start: u64, visit: &mut dyn FnMut(u64, LogRecord) -> bool) -> io::Result<()> {
        match self {
            Data::Memory(records) => {
                for (i, r) in records.iter().enumerate().skip(usize::try_from(start).unwrap_or(usize::MAX)) {
                    if !visit(i as u64 + 1, r.clone()) {
                        break;
                    }
                }
                Ok(())
            }
            Data::File(path) => {
                let mut file = File::open(path)?;
                file.seek(SeekFrom::Start(start))?;
                let mut reader = BufReader::new(file);
                let mut offset = start;
                let mut buf = Vec::new();
                loop {
                    buf.clear();
                    let n = reader.read_until(b'\n', &mut buf)?;
                    if n == 0 {
                        return Ok(());
                    }
                    offset += n as u64;
                    let line = String::from_utf8_lossy(&buf);
                    let line = line.trim();
                    if line.is_empty() {
                        continue;
                    }
                    if let Some(record) = LogRecord::from_line(line) {
                        if !visit(offset, record) {
                            return Ok(());
                        }
                    }
                }
            }
        }
    }
}
/// What `file` of a tool call means, against the folder `dir`: `None` is the
/// current start's log (`current` is its path, empty when there is no file).
/// The current log is read from memory (`memory()`) when saving is off or
/// there is no file. Returns the data and the file's name (`None` for
/// memory without a file).
pub fn resolve(
    dir: &Path,
    current: &Path,
    save_to_file: bool,
    file: Option<&str>,
    memory: &dyn Fn() -> Vec<LogRecord>,
) -> Result<(Data, Option<String>), PxError> {
    let current_name = current.file_name().map(|n| n.to_string_lossy().into_owned());
    let name = match file {
        Some(name) => {
            let plain = Path::new(name).file_name().is_some_and(|n| n == name);
            if !plain || !name.ends_with(".jsonl") {
                return Err(PxError::invalid(format!("/file: {name} is not the name of a log file")));
            }
            Some(name.to_string())
        }
        None => current_name.clone(),
    };
    let is_current = name.is_some() && name == current_name;
    if (file.is_none() && name.is_none()) || (is_current && !save_to_file) {
        return Ok((Data::Memory(memory()), name));
    }
    let Some(name) = name else {
        return Err(PxError::invalid("there is no current log file"));
    };
    let path = dir.join(&name);
    if !path.is_file() {
        return Err(PxError::invalid(format!("/file: no log file named {name}")));
    }
    Ok((Data::File(path), Some(name)))
}
/// One page of matching records.
#[derive(Debug)]
pub struct Page {
    pub records: Vec<LogRecord>,
    /// Where the next page starts; `None` after the last page.
    pub next_cursor: Option<u64>,
}
pub fn page(data: &Data, filter: &Filter, cursor: u64, limit: usize) -> io::Result<Page> {
    let limit = limit.clamp(1, MAX_LIMIT);
    let mut records = Vec::new();
    let mut last = cursor;
    let mut more = false;
    data.scan(cursor, &mut |next, r| {
        if !filter.matches(&r) {
            return true;
        }
        if records.len() == limit {
            more = true;
            return false;
        }
        records.push(r);
        last = next;
        true
    })?;
    Ok(Page { records, next_cursor: more.then_some(last) })
}
/// The records in a time window, as many as `limit`, with the counts of all
/// that matched.
#[derive(Debug, Default)]
pub struct Window {
    pub records: Vec<LogRecord>,
    pub total: u64,
    pub errors: u64,
    pub warnings: u64,
}
pub fn window(data: &Data, filter: &Filter, limit: usize) -> io::Result<Window> {
    let mut w = Window::default();
    data.scan(0, &mut |_, r| {
        if filter.matches(&r) {
            w.total += 1;
            match r.level {
                Level::Error => w.errors += 1,
                Level::Warning => w.warnings += 1,
                _ => {}
            }
            if w.records.len() < limit {
                w.records.push(r);
            }
        }
        true
    })?;
    Ok(w)
}
/// When a capture of a session started and ended in this log.
#[derive(Debug, Default, PartialEq)]
pub struct CaptureSpan {
    pub started_ms: Option<u64>,
    pub ended_ms: Option<u64>,
    /// `completed`, `stopped` or `error`.
    pub reason: Option<String>,
}
/// The `capture started` and `capture ended` lines of capture `index` of
/// `session` (design §6.8).
pub fn find_capture(data: &Data, session: i64, index: u64) -> io::Result<CaptureSpan> {
    let mut span = CaptureSpan::default();
    data.scan(0, &mut |_, r| {
        if r.session != Some(session) || (r.msg != "capture started" && r.msg != "capture ended") {
            return true;
        }
        if r.fields.iter().find(|(k, _)| k == "capture_index").and_then(|(_, v)| v.as_u64()) != Some(index) {
            return true;
        }
        if r.msg == "capture started" {
            span.started_ms.get_or_insert(r.ts_ms);
        } else {
            span.ended_ms.get_or_insert(r.ts_ms);
            span.reason = r.fields.iter().find(|(k, _)| k == "reason").and_then(|(_, v)| v.as_str()).map(str::to_string);
        }
        true
    })?;
    Ok(span)
}
/// What the summary tool reports.
#[derive(Debug, Default)]
pub struct Summary {
    pub total: u64,
    /// `error`, `warning`, `info`, `debug`, `detail`, in this order.
    pub by_level: Vec<(&'static str, u64)>,
    pub by_source: BTreeMap<String, u64>,
    /// The latest errors and warnings, newest first.
    pub recent: Vec<LogRecord>,
    pub first_ms: Option<u64>,
    pub last_ms: Option<u64>,
}
pub fn summarize(data: &Data) -> io::Result<Summary> {
    let mut counts = [0u64; 5];
    let mut s = Summary::default();
    let mut recent: VecDeque<LogRecord> = VecDeque::new();
    data.scan(0, &mut |_, r| {
        s.total += 1;
        counts[r.level as usize - 1] += 1;
        *s.by_source.entry(r.source.clone()).or_insert(0) += 1;
        s.first_ms.get_or_insert(r.ts_ms);
        s.last_ms = Some(r.ts_ms);
        if r.level <= Level::Warning {
            if recent.len() == SUMMARY_RECENT {
                recent.pop_front();
            }
            recent.push_back(r);
        }
        true
    })?;
    let levels = [Level::Error, Level::Warning, Level::Info, Level::Debug, Level::Detail];
    s.by_level = levels.iter().map(|l| (l.as_str(), counts[*l as usize - 1])).collect();
    s.recent = recent.into_iter().rev().collect();
    Ok(s)
}
/// A record as the JSON object of its line.
pub fn record_json(r: &LogRecord) -> Value {
    serde_json::from_str(&r.to_line()).unwrap_or(Value::Null)
}
// ---- the files ----
/// One file of the logs folder.
#[derive(Debug, Clone, PartialEq)]
pub struct FileInfo {
    pub name: String,
    pub bytes: u64,
    pub count: u64,
    pub start_ms: Option<u64>,
    /// The last record's time; for the current file, now.
    pub end_ms: Option<u64>,
    pub current: bool,
}
#[derive(Clone)]
struct Stats {
    modified: Option<SystemTime>,
    bytes: u64,
    count: u64,
    first_ms: Option<u64>,
    last_ms: Option<u64>,
}
/// Counts and times per file, kept while the file's modification time and
/// size stay the same.
static CACHE: Mutex<Option<HashMap<PathBuf, Stats>>> = Mutex::new(None);
fn stats_of(path: &Path) -> io::Result<Stats> {
    let meta = std::fs::metadata(path)?;
    let (modified, bytes) = (meta.modified().ok(), meta.len());
    if let Some(s) = CACHE.lock().unwrap().as_ref().and_then(|m| m.get(path)) {
        if s.modified == modified && s.bytes == bytes {
            return Ok(s.clone());
        }
    }
    let mut stats = Stats { modified, bytes, count: 0, first_ms: None, last_ms: None };
    Data::File(path.to_path_buf()).scan(0, &mut |_, r| {
        stats.count += 1;
        stats.first_ms.get_or_insert(r.ts_ms);
        stats.last_ms = Some(r.ts_ms);
        true
    })?;
    CACHE.lock().unwrap().get_or_insert_with(HashMap::new).insert(path.to_path_buf(), stats.clone());
    Ok(stats)
}
/// The `*.jsonl` files of `dir`, newest first.
pub fn list_files(dir: &Path, current: &Path, now_ms: u64) -> io::Result<Vec<FileInfo>> {
    let mut files = Vec::new();
    for (path, _) in super::sink::list_files(dir)? {
        let Ok(stats) = stats_of(&path) else { continue };
        let is_current = path == current;
        files.push(FileInfo {
            name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            bytes: stats.bytes,
            count: stats.count,
            start_ms: stats.first_ms,
            end_ms: if is_current { Some(now_ms) } else { stats.last_ms },
            current: is_current,
        });
    }
    files.reverse();
    Ok(files)
}
#[cfg(test)]
pub(crate) mod tests {
    use std::{
        fs,
        sync::atomic::{AtomicU32, Ordering},
    };
    use serde_json::json;
    use super::*;
    /// A folder under the temp dir, removed when dropped.
    pub struct TempDir(pub PathBuf);
    impl TempDir {
        pub fn new() -> Self {
            static N: AtomicU32 = AtomicU32::new(0);
            let dir = std::env::temp_dir().join(format!("pxstudio-query-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        /// Writes `name` with these records, one line each.
        pub fn write(&self, name: &str, records: &[LogRecord]) -> PathBuf {
            let text: String = records.iter().map(|r| r.to_line() + "\n").collect();
            let path = self.0.join(name);
            fs::write(&path, text).unwrap();
            path
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    /// A record at `ts_ms` (seconds are enough: `at(10)` is 10 s).
    pub fn rec(secs: u64, level: Level, source: &str, module: Option<&str>, msg: &str) -> LogRecord {
        let mut r = LogRecord::new(level, source, module, msg);
        r.ts_ms = 1_700_000_000_000 + secs * 1000;
        r
    }
    pub fn with(mut r: LogRecord, fields: Vec<(&str, Value)>) -> LogRecord {
        r = r.with_fields(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect());
        r
    }
    fn sample() -> Vec<LogRecord> {
        vec![
            rec(0, Level::Info, "app", Some("start"), "PXStudio started"),
            rec(1, Level::Debug, "sr", Some("dslogic"), "Found new device"),
            rec(2, Level::Warning, "core", None, "Slow read: 12 ms"),
            with(rec(3, Level::Error, "mcp", Some("tools"), "tools/call start_capture"), vec![("session", json!(2)), ("tool", json!("start_capture"))]),
            rec(4, Level::Info, "core", Some("dslogic"), "Opened device"),
        ]
    }
    fn msgs(page: &Page) -> Vec<&str> {
        page.records.iter().map(|r| r.msg.as_str()).collect()
    }
    #[test]
    fn filters() {
        let dir = TempDir::new();
        let data = Data::File(dir.write("a.jsonl", &sample()));
        let run = |f: Filter| page(&data, &f, 0, 100).unwrap();
        assert_eq!(run(Filter::default()).records.len(), 5);
        // Time: both ends included.
        let t = |s: u64| 1_700_000_000_000 + s * 1000;
        assert_eq!(msgs(&run(Filter { from_ms: Some(t(2)), to_ms: Some(t(3)), ..Default::default() })), ["Slow read: 12 ms", "tools/call start_capture"]);
        // Level: at least.
        assert_eq!(run(Filter { min_level: Some(Level::Warning), ..Default::default() }).records.len(), 2);
        assert_eq!(run(Filter { min_level: Some(Level::Info), ..Default::default() }).records.len(), 4);
        assert_eq!(run(Filter { source: Some("core".into()), ..Default::default() }).records.len(), 2);
        assert_eq!(msgs(&run(Filter { module: Some("dslogic".into()), ..Default::default() })), ["Found new device", "Opened device"]);
        assert_eq!(msgs(&run(Filter { session: Some(2), ..Default::default() })), ["tools/call start_capture"]);
        // Keyword: any case, in the message or a text field.
        assert_eq!(msgs(&run(Filter { contains: Some("SLOW".into()), ..Default::default() })), ["Slow read: 12 ms"]);
        assert_eq!(run(Filter { contains: Some("start_capture".into()), ..Default::default() }).records.len(), 1);
        // All together.
        let f = Filter { source: Some("core".into()), min_level: Some(Level::Warning), contains: Some("read".into()), ..Default::default() };
        assert_eq!(run(f).records.len(), 1);
        assert!(run(Filter { source: Some("nobody".into()), ..Default::default() }).records.is_empty());
    }
    #[test]
    fn paging_with_the_cursor() {
        let dir = TempDir::new();
        let records: Vec<_> = (0..7).map(|i| rec(i, Level::Info, "core", None, &format!("m{i}"))).collect();
        let data = Data::File(dir.write("a.jsonl", &records));
        let mut seen = Vec::new();
        let mut cursor = 0;
        let mut pages = 0;
        loop {
            let p = page(&data, &Filter::default(), cursor, 3).unwrap();
            pages += 1;
            seen.extend(p.records.iter().map(|r| r.msg.clone()));
            match p.next_cursor {
                Some(c) => cursor = c,
                None => break,
            }
        }
        assert_eq!(pages, 3);
        assert_eq!(seen, ["m0", "m1", "m2", "m3", "m4", "m5", "m6"]);
        // Exactly a full page is the last one: no next cursor.
        assert_eq!(page(&data, &Filter::default(), 0, 7).unwrap().next_cursor, None);
        // The cursor is a byte offset: the first page's cursor is the length of 3 lines.
        let first = page(&data, &Filter::default(), 0, 3).unwrap();
        let len: usize = records[..3].iter().map(|r| r.to_line().len() + 1).sum();
        assert_eq!(first.next_cursor, Some(len as u64));
        // Filtered paging does not return a cursor that only leads to rows that do not match.
        let f = Filter { contains: Some("m6".into()), ..Default::default() };
        let p = page(&data, &f, 0, 1).unwrap();
        assert_eq!((p.records.len(), p.next_cursor), (1, None));
    }
    #[test]
    fn a_partial_last_line_and_junk_are_skipped() {
        let dir = TempDir::new();
        let path = dir.write("a.jsonl", &sample()[..2]);
        let mut text = fs::read_to_string(&path).unwrap();
        text.push_str("not json at all\n\n");
        let cut = sample()[2].to_line();
        text.push_str(&cut[..cut.len() / 2]);
        fs::write(&path, text).unwrap();
        let p = page(&Data::File(path), &Filter::default(), 0, 100).unwrap();
        assert_eq!(p.records.len(), 2);
        assert_eq!(p.next_cursor, None);
    }
    #[test]
    fn memory_is_read_when_saving_is_off() {
        let dir = TempDir::new();
        let current = dir.write("2026-01-01T00-00-00.jsonl", &sample()[..1]);
        let mem = || sample();
        // Saving on: the file.
        let (data, name) = resolve(&dir.0, &current, true, None, &mem).unwrap();
        assert_eq!((data.label(), name.as_deref()), ("file", Some("2026-01-01T00-00-00.jsonl")));
        // Saving off: the memory buffer, labelled.
        let (data, name) = resolve(&dir.0, &current, false, None, &mem).unwrap();
        assert_eq!((data.label(), name.as_deref()), ("memory", Some("2026-01-01T00-00-00.jsonl")));
        assert_eq!(page(&data, &Filter::default(), 0, 100).unwrap().records.len(), 5);
        // The current file by name is memory too; another file stays a file.
        let other = dir.write("2025-01-01T00-00-00.jsonl", &sample()[..2]);
        assert_eq!(resolve(&dir.0, &current, false, Some("2026-01-01T00-00-00.jsonl"), &mem).unwrap().0.label(), "memory");
        let (data, _) = resolve(&dir.0, &current, false, Some("2025-01-01T00-00-00.jsonl"), &mem).unwrap();
        assert_eq!((data.label(), page(&data, &Filter::default(), 0, 100).unwrap().records.len()), ("file", 2));
        assert!(other.is_file());
        // No file at all (the folder could not be written): memory.
        let (data, name) = resolve(&dir.0, Path::new(""), true, None, &mem).unwrap();
        assert_eq!((data.label(), name), ("memory", None));
        // Paging memory by index.
        let p = page(&data, &Filter::default(), 0, 2).unwrap();
        assert_eq!((p.records.len(), p.next_cursor), (2, Some(2)));
        assert_eq!(page(&data, &Filter::default(), 2, 10).unwrap().records.len(), 3);
    }
    #[test]
    fn file_names_are_checked() {
        let dir = TempDir::new();
        let current = dir.write("a.jsonl", &sample()[..1]);
        let mem = Vec::new;
        for bad in ["../a.jsonl", "sub/a.jsonl", "a.txt", "", "missing.jsonl"] {
            assert!(resolve(&dir.0, &current, true, Some(bad), &mem).is_err(), "{bad}");
        }
        assert!(resolve(&dir.0, &current, true, Some("a.jsonl"), &mem).is_ok());
    }
    #[test]
    fn summary_counts() {
        let dir = TempDir::new();
        let mut records = sample();
        for i in 0..30 {
            records.push(rec(10 + i, Level::Warning, "core", None, &format!("w{i}")));
        }
        let s = summarize(&Data::File(dir.write("a.jsonl", &records))).unwrap();
        assert_eq!(s.total, 35);
        assert_eq!(s.by_level, [("error", 1), ("warning", 31), ("info", 2), ("debug", 1), ("detail", 0)]);
        assert_eq!(s.by_source["core"], 32);
        assert_eq!(s.recent.len(), SUMMARY_RECENT);
        assert_eq!(s.recent[0].msg, "w29");
        assert_eq!(s.first_ms, Some(1_700_000_000_000));
    }
    #[test]
    fn finds_a_capture_by_session_and_index() {
        let started = |t, s, i| with(rec(t, Level::Info, "app", Some("capture"), "capture started"), vec![("session", json!(s)), ("capture_index", json!(i))]);
        let ended = |t, s, i, why| {
            with(rec(t, Level::Info, "app", Some("capture"), "capture ended"), vec![("session", json!(s)), ("capture_index", json!(i)), ("reason", json!(why))])
        };
        let data = Data::Memory(vec![started(10, 1, 1), ended(20, 1, 1, "completed"), started(30, 1, 2), started(32, 2, 1), ended(40, 2, 1, "error")]);
        let t = |s: u64| 1_700_000_000_000 + s * 1000;
        let span = find_capture(&data, 1, 1).unwrap();
        assert_eq!((span.started_ms, span.ended_ms, span.reason.as_deref()), (Some(t(10)), Some(t(20)), Some("completed")));
        let span = find_capture(&data, 1, 2).unwrap();
        assert_eq!((span.started_ms, span.ended_ms), (Some(t(30)), None));
        let span = find_capture(&data, 2, 1).unwrap();
        assert_eq!((span.started_ms, span.reason.as_deref()), (Some(t(32)), Some("error")));
        assert_eq!(find_capture(&data, 3, 1).unwrap(), CaptureSpan::default());
    }
    #[test]
    fn the_file_list_counts_and_caches() {
        let dir = TempDir::new();
        let old = dir.write("2025-01-01T00-00-00.jsonl", &sample()[..2]);
        let cur = dir.write("2026-01-01T00-00-00.jsonl", &sample());
        fs::write(dir.0.join("notes.txt"), "x").unwrap();
        let files = list_files(&dir.0, &cur, 5).unwrap();
        assert_eq!(files.iter().map(|f| (f.name.as_str(), f.count, f.current)).collect::<Vec<_>>(), [("2026-01-01T00-00-00.jsonl", 5, true), ("2025-01-01T00-00-00.jsonl", 2, false)]);
        assert_eq!(files[0].end_ms, Some(5));
        assert_eq!(files[1].end_ms, Some(1_700_000_001_000));
        assert_eq!(files[1].start_ms, Some(1_700_000_000_000));
        assert_eq!(files[1].bytes, fs::metadata(&old).unwrap().len());
        // A grown file is counted again.
        let mut text = fs::read_to_string(&old).unwrap();
        text.push_str(&(rec(9, Level::Info, "app", None, "more").to_line() + "\n"));
        fs::write(&old, text).unwrap();
        assert_eq!(list_files(&dir.0, &cur, 5).unwrap()[1].count, 3);
    }
}
