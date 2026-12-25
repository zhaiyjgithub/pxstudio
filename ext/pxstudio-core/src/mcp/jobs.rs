//! Jobs (design §6.7): work that may take long runs on a thread of its own and
//! the caller polls it with `get_job`, or stops it with `cancel_job`. At most
//! [`MAX_ACTIVE`] run at once; a finished job is kept for [`KEEP`] and then
//! forgotten. The long analysis scans use it, and so does `export_data` (see
//! `tools/README.md`, "Making export_data a job").
use std::{
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use serde_json::{Value, json};
use crate::error::{PxError, PxErrorCode};
/// Jobs running at the same time.
pub const MAX_ACTIVE: usize = 4;
/// How long a finished job stays.
pub const KEEP: Duration = Duration::from_secs(600);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobState {
    Running,
    Done,
    Failed,
    Cancelled,
}
impl JobState {
    pub fn name(self) -> &'static str {
        match self {
            JobState::Running => "running",
            JobState::Done => "done",
            JobState::Failed => "failed",
            JobState::Cancelled => "cancelled",
        }
    }
}
/// What a caller sees of a job.
#[derive(Debug, Clone)]
pub struct JobInfo {
    pub id: String,
    pub kind: String,
    pub state: JobState,
    /// 0 to 1.
    pub progress: f64,
    pub elapsed: Duration,
    pub result: Option<Value>,
    pub error: Option<(PxErrorCode, String)>,
}
impl JobInfo {
    pub fn to_json(&self) -> Value {
        let mut v = json!({
            "job_id": self.id,
            "kind": self.kind,
            "state": self.state.name(),
            "progress": self.progress,
            "elapsed_s": self.elapsed.as_secs_f64(),
        });
        if let Some(r) = &self.result {
            v["result"] = r.clone();
        }
        if let Some((code, message)) = &self.error {
            v["error"] = json!({ "code": code.name(), "message": message });
        }
        v
    }
}
struct Job {
    id: String,
    kind: String,
    state: JobState,
    progress: f64,
    started: Instant,
    finished: Option<Instant>,
    result: Option<Value>,
    error: Option<(PxErrorCode, String)>,
    cancel: Arc<AtomicBool>,
}
impl Job {
    fn info(&self, now: Instant) -> JobInfo {
        JobInfo {
            id: self.id.clone(),
            kind: self.kind.clone(),
            state: self.state,
            progress: self.progress,
            elapsed: self.finished.unwrap_or(now).saturating_duration_since(self.started),
            result: self.result.clone(),
            error: self.error.clone(),
        }
    }
}
#[derive(Default)]
struct Inner {
    next: u64,
    jobs: Vec<Job>,
}
/// The registry of jobs.
pub struct Jobs {
    inner: Mutex<Inner>,
    max_active: usize,
    keep: Duration,
}
/// The registry the tools use.
pub fn jobs() -> &'static Arc<Jobs> {
    static JOBS: OnceLock<Arc<Jobs>> = OnceLock::new();
    JOBS.get_or_init(|| Arc::new(Jobs::new(MAX_ACTIVE, KEEP)))
}
impl Jobs {
    pub fn new(max_active: usize, keep: Duration) -> Self {
        Self { inner: Mutex::new(Inner::default()), max_active, keep }
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Registers a running job. Fails with `sessionBusy` when [`MAX_ACTIVE`] are running.
    pub fn start(self: &Arc<Self>, kind: &str) -> Result<JobHandle, PxError> {
        self.start_at(kind, Instant::now())
    }
    fn start_at(self: &Arc<Self>, kind: &str, now: Instant) -> Result<JobHandle, PxError> {
        let mut g = self.lock();
        self.purge(&mut g, now);
        let running = g.jobs.iter().filter(|j| j.state == JobState::Running).count();
        if running >= self.max_active {
            return Err(PxError::new(
                PxErrorCode::SessionBusy,
                format!("{running} jobs are running, the most at once; wait for one (get_job) or stop one (cancel_job)"),
            ));
        }
        g.next += 1;
        let id = format!("job-{}", g.next);
        let cancel = Arc::new(AtomicBool::new(false));
        g.jobs.push(Job {
            id: id.clone(),
            kind: kind.to_string(),
            state: JobState::Running,
            progress: 0.0,
            started: now,
            finished: None,
            result: None,
            error: None,
            cancel: cancel.clone(),
        });
        Ok(JobHandle { jobs: self.clone(), id, cancel, finished: false })
    }
    /// Forgets the finished jobs older than `keep`.
    fn purge(&self, g: &mut Inner, now: Instant) {
        let keep = self.keep;
        g.jobs.retain(|j| j.finished.is_none_or(|f| now.saturating_duration_since(f) < keep));
    }
    pub fn get(&self, id: &str) -> Option<JobInfo> {
        self.get_at(id, Instant::now())
    }
    fn get_at(&self, id: &str, now: Instant) -> Option<JobInfo> {
        let mut g = self.lock();
        self.purge(&mut g, now);
        g.jobs.iter().find(|j| j.id == id).map(|j| j.info(now))
    }
    /// Every job still known, oldest first.
    pub fn list(&self) -> Vec<JobInfo> {
        let now = Instant::now();
        let mut g = self.lock();
        self.purge(&mut g, now);
        g.jobs.iter().map(|j| j.info(now)).collect()
    }
    /// Stops a running job: it is `cancelled` at once, and its work ends at its next check of the
    /// flag. A job that is not running is left as it is. `None` for an id that is not known.
    /// The flag says whether this call cancelled it.
    pub fn cancel(&self, id: &str) -> Option<(JobInfo, bool)> {
        let now = Instant::now();
        let mut g = self.lock();
        self.purge(&mut g, now);
        let job = g.jobs.iter_mut().find(|j| j.id == id)?;
        let was_running = job.state == JobState::Running;
        if was_running {
            job.cancel.store(true, Ordering::SeqCst);
            job.state = JobState::Cancelled;
            job.finished = Some(now);
        }
        Some((job.info(now), was_running))
    }
    /// Waits until the job is not running, `timeout` passes or `stop` is set; its state then.
    pub fn wait(&self, id: &str, timeout: Duration, stop: &AtomicBool) -> Option<JobInfo> {
        let end = Instant::now() + timeout;
        loop {
            let info = self.get(id)?;
            if info.state != JobState::Running || stop.load(Ordering::SeqCst) || Instant::now() >= end {
                return Some(info);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    fn update(&self, id: &str, f: impl FnOnce(&mut Job)) {
        if let Some(j) = self.lock().jobs.iter_mut().find(|j| j.id == id) {
            f(j);
        }
    }
}
/// What a running job's work holds: its progress, its cancel flag and the way to end it.
pub struct JobHandle {
    jobs: Arc<Jobs>,
    id: String,
    cancel: Arc<AtomicBool>,
    finished: bool,
}
impl JobHandle {
    pub fn id(&self) -> &str {
        &self.id
    }
    /// The flag `cancel_job` sets; work checks it between steps.
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }
    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
    /// A function that sets the progress (0 to 1), for the work to call from where it is.
    pub fn progress_fn(&self) -> Arc<dyn Fn(f64) + Send + Sync> {
        let (jobs, id) = (self.jobs.clone(), self.id.clone());
        Arc::new(move |p| {
            jobs.update(&id, |j| {
                if j.state == JobState::Running {
                    j.progress = p.clamp(0.0, 1.0);
                }
            })
        })
    }
    /// Ends the job with its result. A job cancelled meanwhile stays cancelled; an error with the
    /// code `cancelled` is a cancellation.
    pub fn finish(mut self, result: Result<Value, PxError>) {
        self.finish_inner(result);
    }
    fn finish_inner(&mut self, result: Result<Value, PxError>) {
        self.finished = true;
        let now = Instant::now();
        self.jobs.update(&self.id, |j| {
            if j.state != JobState::Running {
                return;
            }
            j.finished = Some(now);
            match result {
                Ok(v) => {
                    j.state = JobState::Done;
                    j.progress = 1.0;
                    j.result = Some(v);
                }
                Err(e) if e.code == PxErrorCode::Cancelled => j.state = JobState::Cancelled,
                Err(e) => {
                    j.state = JobState::Failed;
                    j.error = Some((e.code, e.message));
                }
            }
        });
    }
}
impl Drop for JobHandle {
    /// Work that ended without finishing (it panicked) fails the job.
    fn drop(&mut self) {
        if !self.finished {
            self.finish_inner(Err(PxError::new(PxErrorCode::InternalError, "the job ended unexpectedly")));
        }
    }
}
/// Runs `work` as a job on a thread of its own; the job's id. Fails with `sessionBusy` when
/// too many jobs run.
pub fn spawn(kind: &str, work: impl FnOnce(&JobHandle) -> Result<Value, PxError> + Send + 'static) -> Result<String, PxError> {
    spawn_on(jobs(), kind, work)
}
/// Starts `work` as a job for a tool that may answer at once or wait. Without `wait` the answer is
/// `{job_id, state: "running", kind}`. With it, this waits for the job to end and returns its result or
/// its error; when `client_gone` is set first, the job is cancelled and the answer is `cancelled`.
pub fn run_job(
    kind: &str,
    wait: bool,
    client_gone: &AtomicBool,
    work: impl FnOnce(&JobHandle) -> Result<Value, PxError> + Send + 'static,
) -> Result<Value, PxError> {
    run_job_on(jobs(), kind, wait, client_gone, work)
}
fn run_job_on(
    jobs: &Arc<Jobs>,
    kind: &str,
    wait: bool,
    client_gone: &AtomicBool,
    work: impl FnOnce(&JobHandle) -> Result<Value, PxError> + Send + 'static,
) -> Result<Value, PxError> {
    let id = spawn_on(jobs, kind, work)?;
    if !wait {
        return Ok(json!({ "job_id": id, "state": "running", "kind": kind }));
    }
    let info = loop {
        let Some(info) = jobs.wait(&id, Duration::from_secs(3600), client_gone) else {
            return Err(PxError::new(PxErrorCode::InternalError, "the job is gone"));
        };
        if info.state != JobState::Running {
            break info;
        }
        if client_gone.load(Ordering::SeqCst) {
            jobs.cancel(&id);
            return Err(PxError::new(PxErrorCode::Cancelled, "the client left; the job was cancelled"));
        }
    };
    match info.state {
        JobState::Done => Ok(info.result.unwrap_or(Value::Null)),
        JobState::Cancelled => Err(PxError::new(PxErrorCode::Cancelled, "the job was cancelled")),
        _ => {
            let (code, message) = info.error.unwrap_or((PxErrorCode::InternalError, "the job failed".into()));
            Err(PxError::new(code, message))
        }
    }
}
fn spawn_on(
    jobs: &Arc<Jobs>,
    kind: &str,
    work: impl FnOnce(&JobHandle) -> Result<Value, PxError> + Send + 'static,
) -> Result<String, PxError> {
    let handle = jobs.start(kind)?;
    let id = handle.id().to_string();
    let spawned = std::thread::Builder::new().name(format!("pxstudio-{id}")).spawn(move || {
        let result = work(&handle);
        handle.finish(result);
    });
    // A thread that cannot start fails the job (its handle was dropped with the closure).
    spawned.map_err(|e| PxError::new(PxErrorCode::InternalError, format!("cannot start a job thread: {e}")))?;
    Ok(id)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn registry(max: usize, keep_s: u64) -> Arc<Jobs> {
        Arc::new(Jobs::new(max, Duration::from_secs(keep_s)))
    }
    #[test]
    fn a_job_runs_and_finishes_with_its_result() {
        let jobs = registry(4, 600);
        let h = jobs.start("scan").unwrap();
        let id = h.id().to_string();
        let info = jobs.get(&id).unwrap();
        assert_eq!((info.state, info.progress, info.kind.as_str()), (JobState::Running, 0.0, "scan"));
        (h.progress_fn())(0.5);
        assert_eq!(jobs.get(&id).unwrap().progress, 0.5);
        (h.progress_fn())(7.0);
        assert_eq!(jobs.get(&id).unwrap().progress, 1.0, "progress is clamped");
        h.finish(Ok(json!({ "n": 1 })));
        let info = jobs.get(&id).unwrap();
        assert_eq!((info.state, info.progress), (JobState::Done, 1.0));
        assert_eq!(info.result, Some(json!({ "n": 1 })));
        let v = info.to_json();
        assert_eq!((v["state"].as_str(), v["result"]["n"].as_i64()), (Some("done"), Some(1)));
        assert!(jobs.get("job-99").is_none());
    }
    #[test]
    fn a_failed_job_keeps_its_error() {
        let jobs = registry(4, 600);
        let h = jobs.start("scan").unwrap();
        let id = h.id().to_string();
        h.finish(Err(PxError::new(PxErrorCode::NoData, "nothing")));
        let info = jobs.get(&id).unwrap();
        assert_eq!(info.state, JobState::Failed);
        assert_eq!(info.error, Some((PxErrorCode::NoData, "nothing".to_string())));
        assert_eq!(info.to_json()["error"]["code"], "noData");
    }
    #[test]
    fn cancel_stops_a_running_job_and_leaves_a_finished_one() {
        let jobs = registry(4, 600);
        let h = jobs.start("scan").unwrap();
        let id = h.id().to_string();
        assert!(!h.is_cancelled());
        let (info, cancelled) = jobs.cancel(&id).unwrap();
        assert_eq!((info.state, cancelled), (JobState::Cancelled, true));
        assert!(h.is_cancelled());
        // The work ends later with a result: the job stays cancelled.
        h.finish(Ok(json!(1)));
        let info = jobs.get(&id).unwrap();
        assert_eq!((info.state, info.result), (JobState::Cancelled, None));
        // Cancelling again, or a finished job, changes nothing.
        let (info, cancelled) = jobs.cancel(&id).unwrap();
        assert_eq!((info.state, cancelled), (JobState::Cancelled, false));
        let h = jobs.start("scan").unwrap();
        let id2 = h.id().to_string();
        h.finish(Ok(json!(2)));
        let (info, cancelled) = jobs.cancel(&id2).unwrap();
        assert_eq!((info.state, cancelled), (JobState::Done, false));
        assert!(jobs.cancel("job-99").is_none());
    }
    #[test]
    fn an_error_code_cancelled_is_a_cancellation() {
        let jobs = registry(4, 600);
        let h = jobs.start("scan").unwrap();
        let id = h.id().to_string();
        h.finish(Err(PxError::new(PxErrorCode::Cancelled, "stopped")));
        assert_eq!(jobs.get(&id).unwrap().state, JobState::Cancelled);
    }
    #[test]
    fn at_most_four_run_at_once() {
        let jobs = registry(MAX_ACTIVE, 600);
        let handles: Vec<_> = (0..MAX_ACTIVE).map(|_| jobs.start("scan").unwrap()).collect();
        let e = jobs.start("scan").err().expect("a fifth job is refused");
        assert_eq!(e.code, PxErrorCode::SessionBusy);
        // A finished or cancelled job frees its place.
        let first = handles[0].id().to_string();
        jobs.cancel(&first).unwrap();
        let again = jobs.start("scan").unwrap();
        assert_eq!(jobs.list().iter().filter(|j| j.state == JobState::Running).count(), MAX_ACTIVE);
        drop(again);
    }
    #[test]
    fn finished_jobs_expire() {
        let jobs = registry(4, 600);
        let t0 = Instant::now();
        let h = jobs.start_at("scan", t0).unwrap();
        let id = h.id().to_string();
        let running = jobs.start_at("scan", t0).unwrap();
        let running_id = running.id().to_string();
        h.finish(Ok(json!(1)));
        let finished = Instant::now();
        // Before the time: kept. After: gone. A running job is never purged.
        assert!(jobs.get_at(&id, finished + Duration::from_secs(599)).is_some());
        assert!(jobs.get_at(&id, finished + Duration::from_secs(601)).is_none());
        assert!(jobs.get_at(&running_id, finished + Duration::from_secs(100_000)).is_some());
        assert_eq!(jobs.list().len(), 1);
    }
    #[test]
    fn a_dropped_handle_fails_the_job() {
        let jobs = registry(4, 600);
        let h = jobs.start("scan").unwrap();
        let id = h.id().to_string();
        drop(h);
        let info = jobs.get(&id).unwrap();
        assert_eq!(info.state, JobState::Failed);
        assert_eq!(info.error.unwrap().0, PxErrorCode::InternalError);
    }
    #[test]
    fn spawn_runs_the_work_on_a_thread_and_cancel_ends_it() {
        let jobs = registry(4, 600);
        let id = spawn_on(&jobs, "count", |h| {
            let progress = h.progress_fn();
            for i in 0..100 {
                if h.is_cancelled() {
                    return Err(PxError::new(PxErrorCode::Cancelled, "stopped"));
                }
                progress(i as f64 / 100.0);
                std::thread::sleep(Duration::from_millis(5));
            }
            Ok(json!({ "counted": 100 }))
        })
        .unwrap();
        let stop = AtomicBool::new(false);
        let done = jobs.wait(&id, Duration::from_secs(10), &stop).unwrap();
        assert_eq!((done.state, done.result), (JobState::Done, Some(json!({ "counted": 100 }))));
        let slow = spawn_on(&jobs, "slow", |h| {
            while !h.is_cancelled() {
                std::thread::sleep(Duration::from_millis(2));
            }
            Ok(json!(null))
        })
        .unwrap();
        // wait times out while it runs, then cancel ends it.
        let waiting = jobs.wait(&slow, Duration::from_millis(30), &stop).unwrap();
        assert_eq!(waiting.state, JobState::Running);
        assert_eq!(jobs.cancel(&slow).unwrap().0.state, JobState::Cancelled);
        // A panic in the work fails the job.
        let boom = spawn_on(&jobs, "boom", |_| panic!("boom")).unwrap();
        let info = jobs.wait(&boom, Duration::from_secs(10), &stop).unwrap();
        assert_eq!(info.state, JobState::Failed);
    }
    #[test]
    fn run_job_answers_at_once_or_waits() {
        let jobs = registry(4, 600);
        let gone = AtomicBool::new(false);
        let started = run_job_on(&jobs, "export", false, &gone, |_| Ok(json!(1))).unwrap();
        assert_eq!((started["state"].clone(), started["kind"].clone()), (json!("running"), json!("export")));
        assert!(jobs.get(started["job_id"].as_str().unwrap()).is_some());
        let done = run_job_on(&jobs, "export", true, &gone, |_| Ok(json!({ "path": "x" }))).unwrap();
        assert_eq!(done, json!({ "path": "x" }));
        let failed = run_job_on(&jobs, "export", true, &gone, |_| Err(PxError::new(PxErrorCode::ExportFailed, "disk full"))).unwrap_err();
        assert_eq!((failed.code, failed.message.as_str()), (PxErrorCode::ExportFailed, "disk full"));
        // The client leaving cancels a job that is waited for.
        let leaving = Arc::new(AtomicBool::new(false));
        let flag = leaving.clone();
        let timer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            flag.store(true, Ordering::SeqCst);
        });
        let e = run_job_on(&jobs, "export", true, &leaving, |h| {
            while !h.is_cancelled() {
                std::thread::sleep(Duration::from_millis(2));
            }
            Ok(json!(null))
        })
        .unwrap_err();
        timer.join().unwrap();
        assert_eq!(e.code, PxErrorCode::Cancelled);
        assert!(jobs.list().iter().any(|j| j.state == JobState::Cancelled));
    }

    #[test]
    fn wait_stops_when_the_client_leaves() {
        let jobs = registry(4, 600);
        let h = jobs.start("scan").unwrap();
        let stop = AtomicBool::new(true);
        let t = Instant::now();
        let info = jobs.wait(h.id(), Duration::from_secs(60), &stop).unwrap();
        assert_eq!(info.state, JobState::Running);
        assert!(t.elapsed() < Duration::from_secs(5));
    }
}
