use crate::{AdapterError, AppId, EngineError};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};

type AppKey = (i32, u64);

#[derive(Default)]
pub(super) struct AppLocks {
    locks: Mutex<HashMap<AppKey, Weak<Mutex<()>>>>,
}

impl AppLocks {
    pub(super) fn for_app(&self, app: &AppId) -> Result<Arc<Mutex<()>>, EngineError> {
        let mut locks = self
            .locks
            .lock()
            .map_err(|_| AdapterError::internal("Legacy engine lock registry is poisoned"))?;
        locks.retain(|_, lock| lock.strong_count() > 0);
        let key = (app.pid, app.started_ms);
        if let Some(lock) = locks.get(&key).and_then(Weak::upgrade) {
            return Ok(lock);
        }
        let lock = Arc::new(Mutex::new(()));
        locks.insert(key, Arc::downgrade(&lock));
        Ok(lock)
    }
}

#[cfg(test)]
#[path = "app_locks_tests.rs"]
mod tests;
