use super::{
    app_locks::AppLocks,
    app_state::LegacyAppState,
    live_app::{LiveApp, not_running, started_ms},
};
use crate::engine::settle::settle_machine::DEFAULT_QUIET;
use crate::storage::state_file::StateFile;
use crate::wait::deadline::sleep;
use crate::{AdapterError, AppId, Deadline, EngineError, PlatformAdapter, RefusalCode};
use std::sync::TryLockError;
use std::time::Duration;

/// Implements the desktop engine contract through a platform adapter.
pub struct LegacyEngine<A> {
    pub(super) adapter: A,
    state: AppLocks,
    pub(super) quiet: Duration,
}

impl<A: PlatformAdapter + Send + Sync> LegacyEngine<A> {
    pub fn new(adapter: A) -> Self {
        Self {
            adapter,
            state: AppLocks::default(),
            quiet: DEFAULT_QUIET,
        }
    }

    /// Sets how many milliseconds without a model change count as quiet.
    pub fn with_quiet_ms(mut self, quiet_ms: u64) -> Self {
        self.quiet = Duration::from_millis(quiet_ms);
        self
    }

    pub(super) fn with_state<T>(
        &self,
        app: &AppId,
        deadline: Deadline,
        run: impl FnOnce(&LiveApp, &mut LegacyAppState, &StateFile) -> Result<T, EngineError>,
    ) -> Result<T, EngineError> {
        let lock = self.state.for_app(app)?;
        let _guard = loop {
            deadline.ensure_remaining()?;
            match lock.try_lock() {
                Ok(guard) => break guard,
                Err(TryLockError::WouldBlock) => {
                    sleep(deadline.remaining_slice(Duration::from_millis(5))?)
                }
                Err(TryLockError::Poisoned(_)) => {
                    return Err(
                        AdapterError::internal("Legacy engine state lock is poisoned").into(),
                    );
                }
            }
        };
        let live = self.live_app(app, deadline)?;
        let file = LegacyAppState::file(&live.id)?;
        let _file_guard = file.lock(deadline, "legacy engine state")?;
        live.verify(&self.adapter, deadline)?;
        let mut state = LegacyAppState::load(&file)?;
        run(&live, &mut state, &file)
    }

    pub(super) fn live_app(&self, app: &AppId, deadline: Deadline) -> Result<LiveApp, EngineError> {
        deadline.ensure_remaining()?;
        let info = self
            .adapter
            .list_apps(deadline)?
            .into_iter()
            .find(|live| {
                i32::try_from(live.pid).ok() == Some(app.pid)
                    && app
                        .bundle_id
                        .as_ref()
                        .is_none_or(|id| live.bundle_id.as_ref() == Some(id))
                    && live.name == app.name
            })
            .ok_or_else(|| not_running(&app.name))?;
        let started = started_ms(&self.adapter, &info, deadline)?;
        if started != app.started_ms {
            return Err(not_running(&app.name));
        }
        LiveApp::new(info, started)
    }
}

pub(super) fn refusal(code: RefusalCode, message: impl Into<String>) -> EngineError {
    EngineError {
        code,
        message: message.into(),
        candidates: Vec::new(),
        details: None,
    }
}

#[cfg(test)]
#[path = "legacy_engine_tests.rs"]
mod tests;
