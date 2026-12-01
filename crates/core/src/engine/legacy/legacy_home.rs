use crate::refs::refs_test_support::HomeGuard;
use std::sync::{Mutex, MutexGuard, PoisonError};

static STATE_ROOT_TESTS: Mutex<()> = Mutex::new(());

/// A private state root for one LegacyEngine test, held under a lock shared by every such test. A test that spawns a
/// process forks while other threads hold state-file locks; the child shares those lock descriptions until it
/// execs, and a test on a frozen virtual clock spends its whole deadline in that window (lock_timeout with an empty
/// /proc/locks). Every test that reads or writes engine state, or spawns, runs under this lock.
pub(super) struct LegacyHome {
    _home: HomeGuard,
    _serial: MutexGuard<'static, ()>,
}

impl LegacyHome {
    pub(super) fn new() -> Self {
        let serial = STATE_ROOT_TESTS
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Self {
            _home: HomeGuard::new(),
            _serial: serial,
        }
    }
}
