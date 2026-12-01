use agent_desktop_core::{AdapterError, EngineTiming, ErrorCode, WINDOW_INVENTORY_TIMEOUT_KIND};
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, OnceLock, mpsc},
    time::{Duration, Instant},
};

#[path = "cg_window_worker_slot.rs"]
mod slot;
#[path = "cg_window_worker_state.rs"]
mod state;

use super::{WindowRecord, cache_scope::CacheScope};
use state::WorkerState;

/// g6 recorded 213 native calls with a 64 ms p99 and cold stalls over 7 s.
pub(in crate::system::window) const CG_CALL_CAP: Duration = Duration::from_secs(1);
const SOURCE: &str = "core_graphics_worker";

type Job = Box<dyn FnOnce(&WorkerState, u64) + Send>;

pub(in crate::system::window) struct CgWorker {
    state: Arc<WorkerState>,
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
        Ok(Self {
            state: WorkerState::start()?,
        })
    }

    pub(in crate::system::window) fn capture<
        T: Send + 'static,
        C: FnOnce() -> Option<Vec<WindowRecord>>,
    >(
        &self,
        deadline: Instant,
        read: impl FnOnce() -> Result<(T, C), AdapterError> + Send + 'static,
        scope: CacheScope,
    ) -> Result<T, AdapterError> {
        let wait_until = deadline.min(Instant::now() + CG_CALL_CAP);
        let _timing = EngineTiming::until("cg_worker_wait", deadline);
        let (answer, result) = mpsc::sync_channel(1);
        self.state.submit(
            deadline,
            wait_until,
            Box::new(move |state, generation| {
                if Instant::now() >= wait_until {
                    let _ = answer.send(Err(state.timeout()));
                    return;
                }
                match catch_unwind(AssertUnwindSafe(read)) {
                    Ok(Ok((result, cache))) => {
                        let captured = Instant::now();
                        let _ = answer.send(Ok(result));
                        if let Some(records) = cache() {
                            state.save_cache(generation, scope, captured, records);
                        }
                    }
                    Ok(Err(error)) => {
                        let _ = answer.send(Err(error));
                    }
                    Err(_) => {
                        let _ = answer.send(Err(AdapterError::internal(
                            "CoreGraphics worker job panicked",
                        )));
                    }
                }
            }),
        )?;
        match result.recv_timeout(wait_until.saturating_duration_since(Instant::now())) {
            Ok(result) => result,
            Err(mpsc::RecvTimeoutError::Timeout) => Err(self.state.timeout()),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(AdapterError::internal(
                "CoreGraphics worker stopped before replying",
            )),
        }
    }

    pub(super) fn cached(&self, pid: i32, instance: &str) -> Vec<WindowRecord> {
        self.state.cached(pid, instance)
    }

    #[cfg(test)]
    pub(super) fn wait_for_idle(&self) {
        self.state
            .wait_until(|slot| slot.running_since.is_none() && !slot.orphaned);
    }
}

#[cfg(test)]
#[path = "cg_window_worker_tests.rs"]
mod tests;
