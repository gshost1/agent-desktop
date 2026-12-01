use agent_desktop_core::{AdapterError, EngineTiming, ErrorCode, WINDOW_INVENTORY_TIMEOUT_KIND};
use std::collections::HashMap;
use std::sync::{
    Arc, Mutex, OnceLock,
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc::{self, Sender},
};
use std::time::{Duration, Instant};

use super::WindowRecord;

/// g6 recorded 213 native calls with a 64 ms p99 and cold stalls over 7 s.
pub(in crate::system::window) const CG_CALL_CAP: Duration = Duration::from_secs(1);
/// Keep up to two caller caps of inventory history. Older records can span a
/// window transition and are unsuitable even for retaining known windows.
const MAX_CACHE_AGE: Duration = Duration::from_secs(2);
const SOURCE: &str = "core_graphics_worker";

type Job = Box<dyn FnOnce(&WorkerState) + Send>;

struct WorkerState {
    busy: AtomicBool,
    started_at: Instant,
    last_capture_ms: AtomicU64,
    records: Mutex<HashMap<i64, (Instant, WindowRecord)>>,
}

pub(in crate::system::window) struct CgWorker {
    jobs: Sender<Job>,
    state: Arc<WorkerState>,
}

pub(in crate::system::window) enum CacheScope {
    All,
    Onscreen,
    Window(i64),
}

pub(in crate::system::window) fn is_stall(error: &AdapterError) -> bool {
    error.code == ErrorCode::Timeout
        && error.details.as_ref().is_some_and(|details| {
            details["kind"] == WINDOW_INVENTORY_TIMEOUT_KIND && details["source"] == SOURCE
        })
}

pub(in crate::system::window) fn worker() -> Result<&'static CgWorker, AdapterError> {
    static WORKER: OnceLock<Result<CgWorker, AdapterError>> = OnceLock::new();
    WORKER
        .get_or_init(CgWorker::start)
        .as_ref()
        .map_err(Clone::clone)
}

impl CgWorker {
    fn start() -> Result<Self, AdapterError> {
        let (jobs, inbox) = mpsc::channel::<Job>();
        let state = Arc::new(WorkerState {
            busy: AtomicBool::new(false),
            started_at: Instant::now(),
            last_capture_ms: AtomicU64::new(0),
            records: Mutex::default(),
        });
        let worker_state = Arc::clone(&state);
        std::thread::Builder::new()
            .name("deskref-core-graphics".into())
            .spawn(move || {
                for job in inbox {
                    job(&worker_state);
                }
            })
            .map_err(|error| {
                AdapterError::internal(format!("Could not start CG worker: {error}"))
            })?;
        Ok(Self { jobs, state })
    }

    pub(in crate::system::window) fn capture<T: Send + 'static>(
        &self,
        deadline: Instant,
        read: impl FnOnce() -> Result<(T, Option<Vec<WindowRecord>>), AdapterError> + Send + 'static,
        scope: CacheScope,
    ) -> Result<T, AdapterError> {
        self.run(deadline, CG_CALL_CAP, move |state| {
            let (result, records) = read()?;
            if let Some(records) = records {
                let captured = Instant::now();
                if let Ok(mut cache) = state.records.lock() {
                    match scope {
                        CacheScope::Window(number) => {
                            cache.remove(&number);
                        }
                        CacheScope::Onscreen => {
                            cache.retain(|_, (_, record)| !record.presence.is_onscreen());
                        }
                        CacheScope::All => cache.clear(),
                    }
                    cache.retain(|_, (at, _)| {
                        captured.saturating_duration_since(*at) < MAX_CACHE_AGE
                    });
                    cache.extend(
                        records
                            .into_iter()
                            .map(|record| (record.window_number, (captured, record))),
                    );
                    state.last_capture_ms.store(
                        elapsed_ms(state.started_at, captured).saturating_add(1),
                        Ordering::Release,
                    );
                }
            }
            Ok(result)
        })
    }

    fn run<T: Send + 'static>(
        &self,
        deadline: Instant,
        cap: Duration,
        read: impl FnOnce(&WorkerState) -> Result<T, AdapterError> + Send + 'static,
    ) -> Result<T, AdapterError> {
        let started = Instant::now();
        let wait_until = deadline.min(started.checked_add(cap).unwrap_or(deadline));
        if started >= wait_until {
            return Err(self.timeout());
        }
        if self
            .state
            .busy
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
            .is_err()
        {
            let _timing = EngineTiming::until("cg_worker_busy", deadline);
            return Err(self.timeout());
        }
        let _timing = EngineTiming::until("cg_worker_wait", deadline);
        let (answer, result) = mpsc::sync_channel(1);
        if self
            .jobs
            .send(Box::new(move |state| {
                let result = read(state);
                state.busy.store(false, Ordering::Release);
                let _ = answer.send(result);
            }))
            .is_err()
        {
            self.state.busy.store(false, Ordering::Release);
            return Err(self.timeout());
        }
        result
            .recv_timeout(wait_until.saturating_duration_since(Instant::now()))
            .map_err(|_| self.timeout())?
    }

    pub(super) fn cached(&self, pid: i32, instance: &str) -> Vec<WindowRecord> {
        let now = Instant::now();
        let Ok(records) = self.state.records.try_lock() else {
            return Vec::new();
        };
        records
            .values()
            .filter(|(captured, record)| {
                now.saturating_duration_since(*captured) < MAX_CACHE_AGE
                    && record.pid == pid
                    && record.process_instance.as_deref() == Some(instance)
            })
            .map(|(_, record)| record.clone())
            .collect()
    }

    fn timeout(&self) -> AdapterError {
        let age = self
            .state
            .last_capture_ms
            .load(Ordering::Acquire)
            .checked_sub(1)
            .map(|captured| {
                elapsed_ms(self.state.started_at, Instant::now()).saturating_sub(captured)
            });
        AdapterError::timeout("CoreGraphics window inventory stalled").with_details(
            serde_json::json!({
                "kind": WINDOW_INVENTORY_TIMEOUT_KIND,
                "source": SOURCE,
                "retryable": true,
                "last_good_age_ms": age,
            }),
        )
    }
}

fn elapsed_ms(start: Instant, end: Instant) -> u64 {
    u64::try_from(end.saturating_duration_since(start).as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
#[path = "cg_window_worker_tests.rs"]
mod tests;
