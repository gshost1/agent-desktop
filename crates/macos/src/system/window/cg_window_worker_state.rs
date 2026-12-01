use agent_desktop_core::{AdapterError, EngineTiming, WINDOW_INVENTORY_TIMEOUT_KIND};
use std::{
    collections::HashMap,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Condvar, Mutex, MutexGuard, mpsc},
    time::{Duration, Instant},
};

use super::{CG_CALL_CAP, CacheScope, Job, SOURCE, WindowRecord, slot::WorkerSlot};

/// Keep up to two caller caps of inventory history for retaining known windows.
const MAX_CACHE_AGE: Duration = Duration::from_secs(2);
/// A blocked native call cannot be cancelled. After 30 s a new caller can replace
/// its worker. At most one retired thread can remain in a call per process.
pub(super) const REPLACE_AFTER: Duration = Duration::from_secs(30);

#[derive(Default)]
pub(super) struct WorkerState {
    slot: Mutex<WorkerSlot>,
    available: Condvar,
    cache: Mutex<HashMap<i64, (Instant, WindowRecord)>>,
    last_capture: Mutex<Option<Instant>>,
}

impl WorkerState {
    pub(super) fn start() -> Result<Arc<Self>, AdapterError> {
        let state = Arc::new(Self::default());
        state.lock_slot()?.jobs = Some(state.spawn(0)?);
        Ok(state)
    }

    fn spawn(self: &Arc<Self>, generation: u64) -> Result<mpsc::Sender<Job>, AdapterError> {
        let (jobs, inbox) = mpsc::channel::<Job>();
        let state = Arc::downgrade(self);
        std::thread::Builder::new()
            .name("deskref-core-graphics".into())
            .spawn(move || {
                for job in inbox {
                    let Some(state) = state.upgrade() else {
                        break;
                    };
                    let _ = catch_unwind(AssertUnwindSafe(|| job(&state, generation)));
                    state.finish(generation);
                }
            })
            .map_err(|error| {
                AdapterError::internal(format!("Could not start CG worker: {error}"))
            })?;
        Ok(jobs)
    }

    pub(super) fn lock_slot(&self) -> Result<MutexGuard<'_, WorkerSlot>, AdapterError> {
        self.slot
            .lock()
            .map_err(|_| AdapterError::internal("CoreGraphics worker state poisoned"))
    }

    pub(super) fn submit(
        self: &Arc<Self>,
        deadline: Instant,
        wait_until: Instant,
        job: Job,
    ) -> Result<(), AdapterError> {
        let mut slot = self.lock_slot()?;
        while let Some(running_since) = slot.running_since {
            let now = Instant::now();
            let _timing = EngineTiming::until("cg_worker_busy", deadline);
            if now >= wait_until {
                return Err(self.timeout());
            }
            if now >= running_since + REPLACE_AFTER && !slot.orphaned {
                let generation = slot.generation + 1;
                slot.jobs = Some(self.spawn(generation)?);
                slot.generation = generation;
                slot.orphaned = true;
                slot.running_since = None;
                break;
            }
            let wait = wait_until
                .min(running_since + CG_CALL_CAP)
                .saturating_duration_since(now);
            if wait.is_zero() {
                return Err(self.timeout());
            }
            (slot, _) = self
                .available
                .wait_timeout(slot, wait)
                .map_err(|_| AdapterError::internal("CoreGraphics worker state poisoned"))?;
        }
        let now = Instant::now();
        if now >= wait_until {
            return Err(self.timeout());
        }
        let sent = slot
            .jobs
            .as_ref()
            .is_some_and(|jobs| jobs.send(job).is_ok());
        if !sent {
            return Err(AdapterError::internal("CoreGraphics worker channel closed"));
        }
        slot.running_since = Some(now);
        Ok(())
    }

    fn finish(&self, generation: u64) {
        if let Ok(mut slot) = self.lock_slot() {
            if slot.generation == generation {
                slot.running_since = None;
            } else {
                slot.orphaned = false;
            }
            self.available.notify_all();
        }
    }

    pub(super) fn save_cache(
        &self,
        generation: u64,
        scope: CacheScope,
        captured: Instant,
        records: Vec<WindowRecord>,
    ) {
        let Ok(slot) = self.lock_slot() else { return };
        if slot.generation != generation {
            return;
        }
        let Ok(mut cache) = self.cache.lock() else {
            return;
        };
        match scope {
            CacheScope::Window(number) => {
                cache.remove(&number);
            }
            CacheScope::Onscreen => cache.retain(|_, (_, record)| !record.presence.is_onscreen()),
            CacheScope::All => cache.clear(),
        }
        cache.retain(|_, (at, _)| captured.saturating_duration_since(*at) < MAX_CACHE_AGE);
        cache.extend(
            records
                .into_iter()
                .map(|record| (record.window_number, (captured, record))),
        );
        if let Ok(mut last) = self.last_capture.lock() {
            *last = Some(captured);
        }
    }

    pub(super) fn cached(&self, pid: i32, instance: &str) -> Vec<WindowRecord> {
        let now = Instant::now();
        let Ok(cache) = self.cache.try_lock() else {
            return Vec::new();
        };
        cache
            .values()
            .filter(|(captured, record)| {
                now.saturating_duration_since(*captured) < MAX_CACHE_AGE
                    && record.pid == pid
                    && record.process_instance.as_deref() == Some(instance)
            })
            .map(|(_, record)| record.clone())
            .collect()
    }

    pub(super) fn timeout(&self) -> AdapterError {
        let age = self
            .last_capture
            .lock()
            .ok()
            .and_then(|last| last.map(|captured| captured.elapsed().as_millis()));
        AdapterError::timeout("CoreGraphics window inventory stalled").with_details(
            serde_json::json!({
                "kind": WINDOW_INVENTORY_TIMEOUT_KIND,
                "source": SOURCE,
                "retryable": true,
                "last_good_age_ms": age,
            }),
        )
    }

    #[cfg(test)]
    pub(super) fn wait_until(&self, ready: impl Fn(&WorkerSlot) -> bool) {
        let (slot, _) = self
            .available
            .wait_timeout_while(self.lock_slot().unwrap(), CG_CALL_CAP, |slot| !ready(slot))
            .unwrap();
        assert!(ready(&slot));
    }

    #[cfg(test)]
    pub(super) fn expire_records(&self) {
        for (captured, _) in self.cache.lock().unwrap().values_mut() {
            *captured -= MAX_CACHE_AGE;
        }
    }
}
