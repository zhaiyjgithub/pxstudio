//! The log file: its name, retention, size limit and the thread that writes
//! it (design §3.4).
//!
//! [`FileOut`] is the file and its rules, synchronous and testable. [`Sink`]
//! puts it behind a bounded queue and a writer thread, so a log call from the
//! core thread only takes a short lock and never does I/O.

use std::{
    collections::VecDeque,
    fs::{self, File, OpenOptions},
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, mpsc},
    thread,
};

use super::record::{Level, LogRecord, file_stamp};

const MB: u64 = 1024 * 1024;

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Files kept in the folder, the current one included.
    pub max_files: usize,
    /// All files together, the current one included.
    pub max_total: u64,
    /// One file; past it the file is closed with a last line.
    pub max_file: u64,
    /// Records waiting for the writer.
    pub queue: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self { max_files: 20, max_total: 100 * MB, max_file: 100 * MB, queue: 8192 }
    }
}

/// The file being written.
pub struct FileOut {
    path: PathBuf,
    out: BufWriter<File>,
    bytes: u64,
    truncated: bool,
    limits: Limits,
}

impl FileOut {
    /// Creates `<dir>/<stamp of now_ms>.jsonl` (the next free second when it
    /// exists), writes `header` as its first line and applies the retention
    /// rules.
    pub fn create(dir: &Path, now_ms: u64, limits: Limits, header: &LogRecord) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let mut second = now_ms / 1000;
        let (path, file) = loop {
            let path = dir.join(format!("{}.jsonl", file_stamp(second * 1000)));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => break (path, file),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => second += 1,
                Err(e) => return Err(e),
            }
        };
        let mut out = Self { path, out: BufWriter::new(file), bytes: 0, truncated: false, limits };
        out.write(header)?;
        apply_retention(dir, &out.path, &limits)?;
        Ok(out)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Bytes written so far.
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    pub fn is_truncated(&self) -> bool {
        self.truncated
    }

    /// Appends `record` and flushes, so a crash loses at most the line being
    /// written. Past the size limit it writes one last line and ignores
    /// everything after.
    pub fn write(&mut self, record: &LogRecord) -> io::Result<()> {
        if self.truncated {
            return Ok(());
        }
        let mut line = record.to_line();
        line.push('\n');
        if self.bytes + line.len() as u64 > self.limits.max_file {
            let mut last = LogRecord::new(Level::Warning, "app", Some("log"), "log truncated: file size limit");
            last.ts_ms = record.ts_ms;
            line = last.to_line();
            line.push('\n');
            self.truncated = true;
        }
        self.out.write_all(line.as_bytes())?;
        self.out.flush()?;
        self.bytes += line.len() as u64;
        Ok(())
    }

    /// Empties the file and writes `header` again; writing may go on after a
    /// truncation.
    pub fn clear(&mut self, header: &LogRecord) -> io::Result<()> {
        let file = OpenOptions::new().write(true).truncate(true).create(true).open(&self.path)?;
        self.out = BufWriter::new(file);
        self.bytes = 0;
        self.truncated = false;
        self.write(header)
    }
}

/// The `.jsonl` files in `dir` as (path, size), oldest first (their names
/// are their start time).
pub fn list_files(dir: &Path) -> io::Result<Vec<(PathBuf, u64)>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "jsonl") && entry.file_type()?.is_file() {
            files.push((path, entry.metadata()?.len()));
        }
    }
    files.sort();
    Ok(files)
}

/// Deletes the oldest files until at most `max_files` are left (the current
/// one counts and is never deleted), then more until all together are at most
/// `max_total` bytes. The deleted paths.
pub fn apply_retention(dir: &Path, current: &Path, limits: &Limits) -> io::Result<Vec<PathBuf>> {
    let mut older: VecDeque<(PathBuf, u64)> = list_files(dir)?.into_iter().filter(|(p, _)| p != current).collect();
    let mut removed = Vec::new();
    let mut remove_oldest = |older: &mut VecDeque<(PathBuf, u64)>| {
        if let Some((path, size)) = older.pop_front() {
            // A file that cannot be deleted (open elsewhere) is left.
            if fs::remove_file(&path).is_ok() {
                removed.push(path);
            }
            return Some(size);
        }
        None
    };
    while older.len() + 1 > limits.max_files.max(1) {
        remove_oldest(&mut older);
    }
    let mut total = fs::metadata(current).map(|m| m.len()).unwrap_or(0) + older.iter().map(|(_, s)| s).sum::<u64>();
    while total > limits.max_total {
        match remove_oldest(&mut older) {
            Some(size) => total -= size,
            None => break,
        }
    }
    Ok(removed)
}

// ---- the writer thread ----

enum Item {
    Record(LogRecord),
    /// Answers when everything before it is written.
    Flush(mpsc::Sender<()>),
    /// Empties the file; answers when done.
    Clear(mpsc::Sender<()>),
    /// Writes the records still queued and ends the thread.
    Stop,
}

#[derive(Default)]
struct Queue {
    items: VecDeque<Item>,
    /// Records in `items`.
    records: usize,
    dropped: u64,
}

struct Shared {
    queue: Mutex<Queue>,
    wake: Condvar,
    limits: Limits,
    header: Mutex<LogRecord>,
}

pub struct Sink {
    shared: Arc<Shared>,
    path: PathBuf,
    thread: Mutex<Option<thread::JoinHandle<()>>>,
}

impl Sink {
    /// Starts the writer thread on `out`. `header` is what the file's first
    /// line says; [`Sink::clear`] writes it again.
    pub fn start(out: FileOut, header: LogRecord) -> Self {
        let shared = Arc::new(Shared {
            queue: Mutex::new(Queue::default()),
            wake: Condvar::new(),
            limits: out.limits,
            header: Mutex::new(header),
        });
        let path = out.path.clone();
        let worker = shared.clone();
        let handle = thread::Builder::new()
            .name("pxstudio-log".into())
            .spawn(move || run(worker, out))
            .expect("spawn the log thread");
        Self { shared, path, thread: Mutex::new(Some(handle)) }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Queues `record`. When the queue is full, the least serious record in
    /// it (the oldest of them) or `record` itself goes, and the writer
    /// leaves a "dropped N records" line.
    pub fn push(&self, record: LogRecord) {
        let mut q = self.shared.queue.lock().unwrap();
        if q.records >= self.shared.limits.queue {
            let worst = q
                .items
                .iter()
                .enumerate()
                .filter_map(|(i, item)| match item {
                    Item::Record(r) => Some((i, r.level)),
                    _ => None,
                })
                // The oldest among the least serious.
                .fold(None::<(usize, Level)>, |best, (i, l)| match best {
                    Some((_, bl)) if bl >= l => best,
                    _ => Some((i, l)),
                });
            q.dropped += 1;
            match worst {
                Some((i, level)) if level > record.level => {
                    q.items.remove(i);
                    q.records -= 1;
                }
                _ => return,
            }
        }
        q.items.push_back(Item::Record(record));
        q.records += 1;
        drop(q);
        self.shared.wake.notify_one();
    }

    fn control(&self, make: impl FnOnce(mpsc::Sender<()>) -> Item) {
        let (tx, rx) = mpsc::channel();
        self.shared.queue.lock().unwrap().items.push_back(make(tx));
        self.shared.wake.notify_one();
        let _ = rx.recv();
    }

    /// Returns when everything queued before is on disk.
    pub fn flush(&self) {
        self.control(Item::Flush);
    }

    /// Empties the file and writes its first line again; returns when done.
    pub fn clear(&self) {
        self.control(Item::Clear);
    }

    /// Writes what is queued and ends the thread.
    pub fn stop(&self) {
        self.shared.queue.lock().unwrap().items.push_back(Item::Stop);
        self.shared.wake.notify_one();
        if let Some(handle) = self.thread.lock().unwrap().take() {
            let _ = handle.join();
        }
    }
}

fn run(shared: Arc<Shared>, mut out: FileOut) {
    let mut failed = false;
    loop {
        let (item, dropped) = {
            let mut q = shared.queue.lock().unwrap();
            loop {
                if let Some(item) = q.items.pop_front() {
                    if matches!(item, Item::Record(_)) {
                        q.records -= 1;
                    }
                    break (item, std::mem::take(&mut q.dropped));
                }
                q = shared.wake.wait(q).unwrap();
            }
        };
        if dropped > 0 && !failed {
            let note = LogRecord::new(Level::Warning, "app", Some("log"), format!("dropped {dropped} records"));
            failed = out.write(&note).is_err();
        }
        match item {
            Item::Record(record) => {
                if !failed {
                    if let Err(e) = out.write(&record) {
                        // Disk full or the file is gone: stop writing, keep running.
                        eprintln!("pxstudio: the log file cannot be written: {e}");
                        failed = true;
                    }
                }
            }
            Item::Flush(done) => {
                let _ = done.send(());
            }
            Item::Clear(done) => {
                let header = shared.header.lock().unwrap().clone();
                failed = out.clear(&header).is_err();
                let _ = done.send(());
            }
            Item::Stop => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log::record::{now_ms, parse_lines};
    use serde_json::{Value, json};

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pxstudio-log-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn header() -> LogRecord {
        LogRecord::new(Level::Info, "app", None, "PXStudio started")
    }

    fn rec(msg: impl Into<String>) -> LogRecord {
        LogRecord::new(Level::Info, "core", None, msg)
    }

    /// A file named like a start at `second`, `size` bytes long.
    fn fake(dir: &Path, second: u64, size: usize) -> PathBuf {
        let path = dir.join(format!("{}.jsonl", file_stamp(second * 1000)));
        fs::write(&path, vec![b'x'; size]).unwrap();
        path
    }

    #[test]
    fn the_file_is_named_by_its_start_and_starts_with_the_header() {
        let dir = temp("name");
        let start = 1_798_025_225_123;
        let mut out = FileOut::create(&dir, start, Limits::default(), &header()).unwrap();
        assert_eq!(out.path().file_name().unwrap(), "2026-12-23T11-27-05.jsonl");
        out.write(&rec("one")).unwrap();
        out.write(&rec("two")).unwrap();
        let text = fs::read_to_string(out.path()).unwrap();
        // Every line is JSON (flushed per line, no waiting for a close).
        for line in text.lines() {
            assert!(serde_json::from_str::<Value>(line).unwrap().is_object());
        }
        let records = parse_lines(&text);
        assert_eq!(records.iter().map(|r| r.msg.as_str()).collect::<Vec<_>>(), ["PXStudio started", "one", "two"]);
        assert_eq!(out.bytes(), text.len() as u64);
        // A second start in the same second gets the next one, not the same file.
        let second = FileOut::create(&dir, start + 10, Limits::default(), &header()).unwrap();
        assert_eq!(second.path().file_name().unwrap(), "2026-12-23T11-27-06.jsonl");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn retention_keeps_the_newest_twenty_files() {
        let dir = temp("count");
        for second in 1..=25 {
            fake(&dir, second * 100, 10);
        }
        fs::write(dir.join("app.log"), "not a log of ours").unwrap();
        let current = fake(&dir, 2600, 10);
        let removed = apply_retention(&dir, &current, &Limits::default()).unwrap();
        assert_eq!(removed.len(), 6);
        let left = list_files(&dir).unwrap();
        assert_eq!(left.len(), 20);
        // The oldest went, the current one stayed, other files are not touched.
        assert!(!removed.iter().any(|p| p == &current));
        assert_eq!(left[0].0.file_name().unwrap(), format!("{}.jsonl", file_stamp(700_000)).as_str());
        assert_eq!(left[19].0, current);
        assert!(dir.join("app.log").exists());
        // Nothing more to do the second time.
        assert!(apply_retention(&dir, &current, &Limits::default()).unwrap().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn retention_keeps_the_total_size_in_bounds() {
        let dir = temp("size");
        for second in 1..=5 {
            fake(&dir, second * 100, 40);
        }
        let current = fake(&dir, 600, 30);
        let limits = Limits { max_total: 100, ..Limits::default() };
        let removed = apply_retention(&dir, &current, &limits).unwrap();
        // 5 * 40 + 30 = 230: the three oldest go (110 left), the fourth too (70).
        assert_eq!(removed.len(), 4);
        let left = list_files(&dir).unwrap();
        assert_eq!(left.iter().map(|(_, s)| s).sum::<u64>(), 70);
        // The current file stays even when it alone is over the limit.
        let tiny = Limits { max_total: 1, ..Limits::default() };
        apply_retention(&dir, &current, &tiny).unwrap();
        let left = list_files(&dir).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].0, current);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_new_file_applies_the_retention() {
        let dir = temp("create");
        for second in 1..=24 {
            fake(&dir, second, 10);
        }
        let out = FileOut::create(&dir, now_ms(), Limits::default(), &header()).unwrap();
        let left = list_files(&dir).unwrap();
        assert_eq!(left.len(), 20);
        assert!(left.iter().any(|(p, _)| p == out.path()));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_over_the_limit_ends_with_a_truncation_line() {
        let dir = temp("truncate");
        let limits = Limits { max_file: 600, ..Limits::default() };
        let mut out = FileOut::create(&dir, now_ms(), limits, &header()).unwrap();
        let mut written = 0;
        while !out.is_truncated() && written < 100 {
            out.write(&rec(format!("line {written}"))).unwrap();
            written += 1;
        }
        assert!(out.is_truncated());
        let size = out.bytes();
        // Later records are ignored.
        out.write(&rec("after")).unwrap();
        out.write(&rec("after again")).unwrap();
        assert_eq!(out.bytes(), size);
        let text = fs::read_to_string(out.path()).unwrap();
        assert_eq!(text.len() as u64, size);
        let records = parse_lines(&text);
        assert_eq!(records.last().unwrap().msg, "log truncated: file size limit");
        assert!(!text.contains("after"));
        // Clearing starts the file over.
        out.clear(&header()).unwrap();
        assert!(!out.is_truncated());
        out.write(&rec("fresh")).unwrap();
        let records = parse_lines(&fs::read_to_string(out.path()).unwrap());
        assert_eq!(records.iter().map(|r| r.msg.as_str()).collect::<Vec<_>>(), ["PXStudio started", "fresh"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_last_line_cut_by_a_crash_is_skipped() {
        let dir = temp("crash");
        let mut out = FileOut::create(&dir, now_ms(), Limits::default(), &header()).unwrap();
        out.write(&rec("whole")).unwrap();
        let path = out.path().to_path_buf();
        // The process died in the middle of a line.
        let mut file = OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(rec("cut").to_line()[..30].as_bytes()).unwrap();
        let records = parse_lines(&fs::read_to_string(&path).unwrap());
        assert_eq!(records.iter().map(|r| r.msg.as_str()).collect::<Vec<_>>(), ["PXStudio started", "whole"]);
        let _ = fs::remove_dir_all(&dir);
    }

    fn sink(dir: &Path, limits: Limits) -> Sink {
        let out = FileOut::create(dir, now_ms(), limits, &header()).unwrap();
        Sink::start(out, header())
    }

    #[test]
    fn the_writer_thread_writes_in_order_and_clears() {
        let dir = temp("thread");
        let sink = sink(&dir, Limits::default());
        for i in 0..50 {
            sink.push(rec(format!("n{i}")).with_fields(vec![("i".into(), json!(i))]));
        }
        sink.flush();
        let text = fs::read_to_string(sink.path()).unwrap();
        let records = parse_lines(&text);
        assert_eq!(records.len(), 51);
        assert_eq!(records[50].msg, "n49");
        assert_eq!(records[1].msg, "n0");
        sink.clear();
        sink.push(rec("after clear"));
        sink.flush();
        let records = parse_lines(&fs::read_to_string(sink.path()).unwrap());
        assert_eq!(records.iter().map(|r| r.msg.as_str()).collect::<Vec<_>>(), ["PXStudio started", "after clear"]);
        sink.stop();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_full_queue_drops_the_least_serious() {
        // A sink whose thread does not run, so the queue only fills.
        let limits = Limits { queue: 4, ..Limits::default() };
        let shared = Arc::new(Shared {
            queue: Mutex::new(Queue::default()),
            wake: Condvar::new(),
            limits,
            header: Mutex::new(header()),
        });
        let idle = Sink { shared, path: PathBuf::new(), thread: Mutex::new(None) };
        let level = |l: Level, m: &str| LogRecord::new(l, "core", None, m);
        idle.push(level(Level::Detail, "d1"));
        idle.push(level(Level::Info, "i1"));
        idle.push(level(Level::Debug, "g1"));
        idle.push(level(Level::Detail, "d2"));
        // Full. An error pushes out the oldest detail.
        idle.push(level(Level::Error, "e1"));
        // A detail is itself the least serious: it is the one dropped.
        idle.push(level(Level::Detail, "d3"));
        // A warning pushes out the other detail.
        idle.push(level(Level::Warning, "w1"));
        let mut q = idle.shared.queue.lock().unwrap();
        assert_eq!(q.dropped, 3);
        let kept: Vec<String> = q
            .items
            .drain(..)
            .filter_map(|i| match i {
                Item::Record(r) => Some(r.msg),
                _ => None,
            })
            .collect();
        assert_eq!(kept, ["i1", "g1", "e1", "w1"]);
    }

    #[test]
    fn the_writer_reports_what_was_dropped() {
        let dir = temp("dropnote");
        let sink = sink(&dir, Limits { queue: 2, ..Limits::default() });
        // Many records at once from one thread against a writer that is busy
        // on a lock the test holds.
        let held = sink.shared.queue.lock().unwrap();
        drop(held);
        for i in 0..2000 {
            sink.push(rec(format!("r{i}")));
        }
        sink.flush();
        let records = parse_lines(&fs::read_to_string(sink.path()).unwrap());
        let written = records.iter().filter(|r| r.msg.starts_with('r')).count();
        let notes: u64 = records
            .iter()
            .filter_map(|r| r.msg.strip_prefix("dropped ").and_then(|m| m.strip_suffix(" records")).and_then(|n| n.parse::<u64>().ok()))
            .sum();
        // Every record is written or counted as dropped.
        assert_eq!(written as u64 + notes, 2000);
        sink.stop();
        let _ = fs::remove_dir_all(&dir);
    }
}
