//! The last entries in memory (design §3.5): what the Log tools read when
//! the log is not saved to a file.

use std::{
    collections::VecDeque,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

use super::record::LogRecord;

/// Entries kept.
pub const CAPACITY: usize = 5000;

pub struct Ring {
    capacity: usize,
    records: Mutex<VecDeque<(u64, LogRecord)>>,
    /// The `seq` of the newest record; 0 before the first.
    last: AtomicU64,
}

impl Ring {
    pub fn new(capacity: usize) -> Self {
        Self { capacity, records: Mutex::new(VecDeque::new()), last: AtomicU64::new(0) }
    }

    pub fn push(&self, record: LogRecord) {
        let mut records = self.records.lock().unwrap();
        if records.len() >= self.capacity {
            records.pop_front();
        }
        let seq = self.last.load(Ordering::Relaxed) + 1;
        records.push_back((seq, record));
        self.last.store(seq, Ordering::Release);
    }

    /// The entries kept, oldest first.
    pub fn snapshot(&self) -> Vec<LogRecord> {
        self.records.lock().unwrap().iter().map(|(_, r)| r.clone()).collect()
    }
    /// The `seq` of the newest record (records get 1, 2, 3, ...); 0 when none
    /// was pushed. One atomic load.
    pub fn last_seq(&self) -> u64 {
        self.last.load(Ordering::Acquire)
    }
    /// The records with a `seq` above `after`, oldest first, with their `seq`.
    pub fn since(&self, after: u64) -> Vec<(u64, LogRecord)> {
        let records = self.records.lock().unwrap();
        records.iter().filter(|(seq, _)| *seq > after).cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.records.lock().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn clear(&self) {
        self.records.lock().unwrap().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log::record::Level;

    #[test]
    fn seq_grows_and_since_returns_the_newer() {
        let ring = Ring::new(3);
        assert_eq!(ring.last_seq(), 0);
        for i in 0..5 {
            ring.push(LogRecord::new(Level::Info, "app", None, format!("m{i}")));
        }
        assert_eq!(ring.last_seq(), 5);
        let seqs: Vec<_> = ring.since(0).into_iter().map(|(s, _)| s).collect();
        assert_eq!(seqs, [3, 4, 5]);
        let newer: Vec<_> = ring.since(4).into_iter().map(|(s, r)| (s, r.msg)).collect();
        assert_eq!(newer, [(5, "m4".to_string())]);
        assert!(ring.since(5).is_empty());
        ring.clear();
        ring.push(LogRecord::new(Level::Info, "app", None, "x"));
        assert_eq!(ring.last_seq(), 6);
    }
    #[test]
    fn it_keeps_the_newest() {
        let ring = Ring::new(3);
        assert!(ring.is_empty());
        for i in 0..5 {
            ring.push(LogRecord::new(Level::Info, "app", None, format!("m{i}")));
        }
        let kept: Vec<_> = ring.snapshot().into_iter().map(|r| r.msg).collect();
        assert_eq!(kept, ["m2", "m3", "m4"]);
        ring.clear();
        assert_eq!(ring.len(), 0);
    }
}
