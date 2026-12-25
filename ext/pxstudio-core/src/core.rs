//! The core thread (design §4.1).
//!
//! One thread per process owns the `pv::util::EventLoop`, the `SigSession` and
//! the services; pxcore runs its timers and queued connections on that loop,
//! so every call into it runs on that thread. Rust queues
//! closures ([`call`]) and gets their results back through a oneshot
//! channel, which any executor can await: NSH tasks, or
//! `futures_executor::block_on` in plain tests.
//!
//! Core callbacks push [`CoreEvent`]s from whatever thread they fire on;
//! [`subscribe`] hands each listener (one pump per NSH surface, a test) its
//! own unbounded channel.
//!
//! Nothing here touches NSH.

use std::{
    collections::VecDeque,
    future::Future,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU8, Ordering},
    },
};

use futures_channel::{mpsc, oneshot};

use crate::{
    error::{PxError, PxErrorCode},
    ffi::ffi,
    paths,
};

pub use crate::ffi::ffi::{CoreEvent, EventKind};

static SUBSCRIBERS: Mutex<Vec<mpsc::UnboundedSender<CoreEvent>>> = Mutex::new(Vec::new());

/// A channel of the core's events from now on.
pub fn subscribe() -> mpsc::UnboundedReceiver<CoreEvent> {
    let (tx, rx) = mpsc::unbounded();
    SUBSCRIBERS.lock().unwrap().push(tx);
    rx
}

/// Takes an event from a core callback (any thread, from C++).
pub(crate) fn core_push_event(event: CoreEvent) {
    crate::render::core_event(&event);
    crate::log::capture::core_event(&event);
    let mut subscribers = SUBSCRIBERS.lock().unwrap();
    subscribers.retain(|tx| tx.unbounded_send(event.clone()).is_ok());
}

/// Resolves after `ms` milliseconds, on any executor (a sleeping helper
/// thread; for the occasional poll while waiting for the core).
pub fn delay(ms: u64) -> impl Future<Output = ()> {
    let (tx, rx) = oneshot::channel::<()>();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        let _ = tx.send(());
    });
    async move {
        let _ = rx.await;
    }
}

type Job = Box<dyn FnOnce() + Send>;

static JOBS: Mutex<VecDeque<Job>> = Mutex::new(VecDeque::new());
static STARTED: OnceLock<()> = OnceLock::new();
static INIT_ERROR: OnceLock<PxError> = OnceLock::new();

const STARTING: u8 = 0;
const READY: u8 = 1;
const FAILED: u8 = 2;
static STATE: AtomicU8 = AtomicU8::new(STARTING);

/// Starts the core thread once per process. Returns at once; calls queued
/// meanwhile run once the core is initialised.
pub fn start() {
    STARTED.get_or_init(|| {
        crate::log::init();
        std::thread::Builder::new()
            .name("pxstudio-core".into())
            .spawn(run)
            .expect("spawn the core thread");
    });
}

fn run() {
    let options = ffi::CoreOptions {
        lib_dir: paths::lib_dir().to_string_lossy().into_owned(),
        resource_dir: paths::resource_dir().to_string_lossy().into_owned(),
    };
    match ffi::init_core(&options) {
        Ok(()) => {
            STATE.store(READY, Ordering::SeqCst);
            // The jobs queued meanwhile run from the event loop, like every
            // later one, so they hold the render lock (crate::render).
            ffi::wake_core();
            ffi::exec_core();
        }
        Err(e) => {
            let _ = INIT_ERROR.set(PxError::new(
                PxErrorCode::InternalError,
                format!("the core failed to start: {}", e.what()),
            ));
            STATE.store(FAILED, Ordering::SeqCst);
            // Dropping the jobs cancels their callers.
            JOBS.lock().unwrap().clear();
        }
    }
}

/// Runs the queued jobs (the core thread, from C++).
pub(crate) fn core_drain_jobs() {
    loop {
        let job = JOBS.lock().unwrap().pop_front();
        let Some(job) = job else { break };
        // A panic must not unwind into C++; the caller sees its channel
        // close instead.
        let _ = catch_unwind(AssertUnwindSafe(job));
    }
}

fn post(job: Job) -> Result<(), PxError> {
    start();
    if let Some(e) = INIT_ERROR.get() {
        return Err(e.clone());
    }
    JOBS.lock().unwrap().push_back(job);
    match STATE.load(Ordering::SeqCst) {
        READY => ffi::wake_core(),
        FAILED => {
            JOBS.lock().unwrap().clear();
            return Err(INIT_ERROR.get().cloned().unwrap_or_else(internal));
        }
        // The core thread drains the queue once it is ready.
        _ => {}
    }
    Ok(())
}

fn internal() -> PxError {
    PxError::new(PxErrorCode::InternalError, "the core thread dropped the call")
}

/// Runs `f` on the core thread; resolves with its result.
pub fn call<R: Send + 'static>(
    f: impl FnOnce() -> R + Send + 'static,
) -> impl Future<Output = Result<R, PxError>> {
    let (tx, rx) = oneshot::channel();
    let posted = post(Box::new(move || {
        let _ = tx.send(f());
    }));
    async move {
        posted?;
        rx.await
            .map_err(|_| INIT_ERROR.get().cloned().unwrap_or_else(internal))
    }
}

/// [`call`] for a closure that fails with a [`PxError`].
pub fn try_call<R: Send + 'static>(
    f: impl FnOnce() -> Result<R, PxError> + Send + 'static,
) -> impl Future<Output = Result<R, PxError>> {
    let call = call(f);
    async move { call.await? }
}
