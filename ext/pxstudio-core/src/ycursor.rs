//! Y cursors: horizontal voltage cursors on analog and oscilloscope lanes.
//!
//! PXTOOL keeps its voltage cursors in the view (`xcursor.cpp`); PXStudio
//! keeps them here, in Rust, because they are plain data (a channel and a
//! value in volts) that pxcore does not need. The store is one per process,
//! like the renderer's view mirror: `ViewState.yCursors` and the renderer
//! both read it, and every change wakes both.
//!
//! A device change, a mode change and the start of a capture clear it
//! ([`clears_on_message`]), and a change of the signal list drops the cursors
//! whose channel is no longer an enabled analog or oscilloscope channel of the
//! same kind ([`prune_later`]): a value in volts means nothing against another
//! channel or another vertical scale.

use std::sync::Mutex;

use crate::{
    core::{self, CoreEvent, EventKind},
    ffi::ffi,
    model::TraceKind,
    render,
};

/// A voltage cursor: a level on one channel's lane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct YCursor {
    /// Stable while it exists (its own sequence, apart from the time cursors').
    pub key: u64,
    /// The analog or oscilloscope channel's index.
    pub channel: i32,
    /// The channel's libsigrok type (10001 oscilloscope, 10002 analog) when it was added.
    kind: i32,
    pub volts: f64,
}

#[derive(Default)]
struct Store {
    next: u64,
    list: Vec<YCursor>,
}

static STORE: Mutex<Store> = Mutex::new(Store { next: 1, list: Vec::new() });

/// The cursors, in the order they were added.
pub fn list() -> Vec<YCursor> {
    STORE.lock().unwrap().list.clone()
}

/// Adds a cursor on `channel` at `volts`; its key.
pub fn add(channel: i32, kind: i32, volts: f64) -> u64 {
    let mut s = STORE.lock().unwrap();
    let key = s.next;
    s.next += 1;
    s.list.push(YCursor { key, channel, kind, volts });
    key
}

/// Moves cursor `key`; false when there is none.
pub fn move_to(key: u64, volts: f64) -> bool {
    let mut s = STORE.lock().unwrap();
    match s.list.iter_mut().find(|c| c.key == key) {
        Some(c) => {
            c.volts = volts;
            true
        }
        None => false,
    }
}

/// Removes cursor `key`; false when there is none.
pub fn remove(key: u64) -> bool {
    let mut s = STORE.lock().unwrap();
    let before = s.list.len();
    s.list.retain(|c| c.key != key);
    s.list.len() != before
}

/// Removes every cursor; whether there were any.
pub fn clear() -> bool {
    let mut s = STORE.lock().unwrap();
    let had = !s.list.is_empty();
    s.list.clear();
    had
}

/// Drops the cursors whose channel is not in `analog` (`(index, kind)` of the
/// enabled analog and oscilloscope traces); whether any went.
pub fn prune(analog: &[(i32, i32)]) -> bool {
    let mut s = STORE.lock().unwrap();
    let before = s.list.len();
    s.list.retain(|c| analog.contains(&(c.channel, c.kind)));
    s.list.len() != before
}

/// After a change of the signal list (any thread): drops the cursors that no
/// longer have their channel, on the core thread, which owns the trace list.
pub fn prune_later() {
    if STORE.lock().unwrap().list.is_empty() {
        return;
    }
    drop(core::call(|| {
        let analog: Vec<(i32, i32)> =
            ffi::traces().iter().filter(|t| t.enabled && TraceKind::from_raw(t.kind) != TraceKind::Logic).map(|t| (t.index, t.kind)).collect();
        if prune(&analog) {
            notify();
        }
    }));
}

/// Tells the renderer and the view state's readers that the cursors changed
/// (any thread).
pub fn notify() {
    render::changed();
    core::core_push_event(CoreEvent { kind: EventKind::ViewChanged, code: 0, value: 0, text: String::new() });
}

/// Whether a core message ends the cursors' meaning: the start of a capture
/// (5001), a mode change (6005), and a device change, detach or switch
/// (6006, 6007, 6009).
pub fn clears_on_message(code: i64) -> bool {
    matches!(code, 5001 | 6005 | 6006 | 6007 | 6009)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The store is process-wide: tests that use it take turns.
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn cursors_add_move_remove_and_clear() {
        let _guard = TEST_LOCK.lock().unwrap();
        clear();
        let a = add(0, 10001, 0.5);
        let b = add(0, 10001, -0.25);
        assert_ne!(a, b);
        assert_eq!(list(), vec![YCursor { key: a, channel: 0, kind: 10001, volts: 0.5 }, YCursor { key: b, channel: 0, kind: 10001, volts: -0.25 }]);
        assert!(move_to(a, 1.5));
        assert!(!move_to(b + 99, 1.0));
        assert_eq!(list()[0].volts, 1.5);
        assert!(remove(a));
        assert!(!remove(a));
        assert_eq!(list().len(), 1);
        assert!(clear());
        assert!(!clear());
        assert!(list().is_empty());
    }

    #[test]
    fn a_signal_change_drops_the_cursors_that_lost_their_channel() {
        let _guard = TEST_LOCK.lock().unwrap();
        clear();
        let keep = add(0, 10001, 0.0);
        let other_kind = add(1, 10001, 0.0);
        let gone = add(2, 10002, 0.0);
        // Channel 1 became a slow analog channel, channel 2 is off.
        assert!(prune(&[(0, 10001), (1, 10002)]));
        assert_eq!(list().iter().map(|c| c.key).collect::<Vec<_>>(), vec![keep]);
        assert!(!prune(&[(0, 10001)]));
        let _ = (other_kind, gone);
        clear();
    }

    #[test]
    fn device_capture_and_mode_changes_clear() {
        for code in [5001, 6005, 6006, 6007, 6009] {
            assert!(clears_on_message(code), "{code}");
        }
        // Frames, options, the data pool and the end of a capture keep them.
        for code in [5002, 5004, 5007, 6003, 6004, 6013, 7001, 8001] {
            assert!(!clears_on_message(code), "{code}");
        }
    }
}
