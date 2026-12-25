//! The last entries in memory (design §3.5): what the Log tools read when
//! the log is not saved to a file.

use std::{collections::VecDeque, sync::Mutex};

use super::record::LogRecord;

/// Entries kept.
pub const CAPACITY: usize = 5000;

pub struct Ring {
    capacity: usize,
    records: Mutex<VecDeque<LogRecord>>,
}

impl Ring {
    pub fn new(capacity: usize) -> Self {
        Self { capacity, records: Mutex::new(VecDeque::new()) }
    }

    pub fn push(&self, record: LogRecord) {
        let mut records = self.records.lock().unwrap();
        if records.len() >= self.capacity {
            records.pop_front();
        }
        records.push_back(record);
    }

    /// The entries kept, oldest first.
    pub fn snapshot(&self) -> Vec<LogRecord> {
        self.records.lock().unwrap().iter().cloned().collect()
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
