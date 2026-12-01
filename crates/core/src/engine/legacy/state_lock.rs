//! A directory lock prevents a concurrent open from acquiring a state lock after its folder is removed.
//! State operations hold the directory lock only while opening and trying the app lock.
//! A held lock is released by another process or thread as real time passes, so the wait for it runs on the
//! real clock: it ends when the caller's deadline expires or when that deadline's remaining time has passed in real
//! time, whichever comes first, so a frozen test clock neither ends it early nor lets it wait forever.

use crate::storage::{private_file::open_private_lock, state_io_error::state_io_error};
use crate::{AdapterError, Deadline};
use std::fs::{File, TryLockError};
use std::path::Path;
use std::time::Duration;

const LOCK_POLL_INTERVAL: Duration = Duration::from_millis(10);

pub(super) fn acquire(
    root: &Path,
    directory: &Path,
    deadline: Deadline,
) -> Result<File, AdapterError> {
    let mut contention_count = 0_u64;
    let budget = deadline.remaining();
    let started = std::time::Instant::now();
    while !deadline.is_expired() && started.elapsed() < budget {
        if let Some(lock) = try_acquire(root, directory)? {
            deadline.ensure_remaining()?;
            return Ok(lock);
        }
        contention_count = contention_count.saturating_add(1);
        std::thread::sleep(
            budget
                .saturating_sub(started.elapsed())
                .min(LOCK_POLL_INTERVAL),
        );
    }
    Err(deadline.timeout_error().with_details(serde_json::json!({
        "kind": "lock_timeout",
        "purpose": "legacy engine state",
        "path": "state.json.lock",
        "contention_count": contention_count,
    })))
}

fn try_acquire(root: &Path, directory: &Path) -> Result<Option<File>, AdapterError> {
    let gate = open_private_lock(&root.join(".prune.lock"), true).map_err(state_io_error)?;
    match gate.try_lock_shared() {
        Ok(()) => try_app_lock(directory),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(state_io_error(error)),
    }
}

pub(super) fn try_app_lock(directory: &Path) -> Result<Option<File>, AdapterError> {
    let lock =
        open_private_lock(&directory.join("state.json.lock"), true).map_err(state_io_error)?;
    match lock.try_lock() {
        Ok(()) => Ok(Some(lock)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(state_io_error(error)),
    }
}

pub(super) fn try_prune_lock(root: &Path) -> Option<File> {
    let gate = open_private_lock(&root.join(".prune.lock"), true).ok()?;
    gate.try_lock().ok()?;
    Some(gate)
}

#[cfg(test)]
#[path = "state_lock_tests.rs"]
mod tests;
