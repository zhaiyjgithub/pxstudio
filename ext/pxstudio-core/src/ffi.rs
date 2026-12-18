//! The C++ ↔ Rust boundary (`cxx`). The C++ side is a thin adapter over
//! pxcore's service layer (`cpp/bridge.{h,cpp}`); nothing of pxcore's
//! internals crosses it.
//!
//! Threading: `init_core`, `exec_core` and every query or command run on
//! the core thread (the one that owns the `QCoreApplication`). Only
//! `wake_core` may be called from any thread. The C++ side calls
//! `core_push_event` from whichever thread a core callback fires on.

use crate::core::core_drain_jobs;

#[cxx::bridge(namespace = "pxbridge")]
pub mod ffi {
    /// Where the core finds its runtime files.
    struct CoreOptions {
        /// The folder whose `c_decoders/` holds the C decoder plugins.
        lib_dir: String,
        /// `core/resources`: demo data (`demo/`) and firmware (`res/`).
        resource_dir: String,
    }

    /// A device libsigrok lists.
    struct DeviceEntry {
        id: String,
        name: String,
        active: bool,
    }

    extern "Rust" {
        /// Runs the jobs Rust queued for the core thread.
        fn core_drain_jobs();
    }

    unsafe extern "C++" {
        include!("bridge.h");

        /// Creates the QCoreApplication and initialises libsigrok,
        /// libsigrokdecode and the session on the demo device.
        fn init_core(options: &CoreOptions) -> Result<()>;
        /// Runs the core thread's event loop until `quit`.
        fn exec_core() -> i32;
        /// Asks the core thread to call `core_drain_jobs` (any thread).
        fn wake_core();

        fn device_list() -> Vec<DeviceEntry>;
    }
}
