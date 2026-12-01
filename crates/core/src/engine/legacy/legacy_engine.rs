use super::{
    app_locks::AppLocks,
    app_state::LegacyAppState,
    live_app::{LiveApp, not_running, started_ms},
    state_lock, state_prune, state_root,
};
use crate::engine::settle::settle_machine::DEFAULT_QUIET;
use crate::storage::state_file::StateFile;
use crate::wait::deadline::sleep;
use crate::{AdapterError, AppId, Deadline, EngineError, PlatformAdapter, RefusalCode};
use std::path::PathBuf;
use std::sync::{
    TryLockError,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

const PRUNE_BUDGET_MS: u64 = 500;

/// Implements the desktop engine contract through a platform adapter.
pub struct LegacyEngine<A> {
    pub(super) adapter: A,
    state: AppLocks,
    state_root: Option<PathBuf>,
    state_pruned: AtomicBool,
    pub(super) pointer_input: bool,
    pub(super) quiet: Duration,
}

impl<A: PlatformAdapter + Send + Sync> LegacyEngine<A> {
    pub fn new(adapter: A) -> Self {
        Self {
            adapter,
            state: AppLocks::default(),
            state_root: None,
            state_pruned: AtomicBool::new(false),
            pointer_input: false,
            quiet: DEFAULT_QUIET,
        }
    }

    /// Stores LegacyEngine state under an explicit deskref root.
    pub fn with_state_root(mut self, root: PathBuf) -> Self {
        self.state_root = Some(root);
        self
    }

    /// Enables actions that require the cursor or a physical click fallback.
    pub fn with_pointer_input(mut self, allowed: bool) -> Self {
        self.pointer_input = allowed;
        self
    }

    pub(super) fn state_directory(&self) -> Result<PathBuf, EngineError> {
        let root = match &self.state_root {
            Some(root) => root.clone(),
            None => state_root::configured()?,
        };
        Ok(state_root::legacy_directory(&root))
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
        deadline.ensure_remaining()?;
        let directory = self.state_directory()?;
        if !self.state_pruned.swap(true, Ordering::Relaxed) {
            state_prune::remove_old_instances(
                &self.adapter,
                &directory,
                app,
                deadline.capped(Duration::from_millis(PRUNE_BUDGET_MS)),
            );
        }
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
        let file = state_root::app_file(&directory, &live.id);
        let app_directory = file
            .path()
            .parent()
            .ok_or_else(|| AdapterError::internal("Legacy engine state has no parent directory"))?;
        let _file_guard = state_lock::acquire(&directory, app_directory, deadline)?;
        live.verify(&self.adapter, deadline)?;
        deadline.ensure_remaining()?;
        let mut state = LegacyAppState::load(&file)?;
        if state.renderer.probe(&self.adapter, live.info.pid, deadline) {
            live.verify(&self.adapter, deadline)?;
            state.save(&file)?;
        }
        let previous_renderer = state.renderer.clone();
        let result = run(&live, &mut state, &file);
        if result.is_err() && state.renderer != previous_renderer {
            let saved = LegacyAppState::load(&file).and_then(|mut saved| {
                if saved.renderer == state.renderer {
                    return Ok(());
                }
                saved.renderer = state.renderer;
                saved.save(&file)
            });
            if let Err(error) = saved {
                tracing::debug!(code = ?error.code, "Could not save the renderer activation result");
            }
        }
        result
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

#[cfg(test)]
#[path = "smoke_tests.rs"]
mod smoke_tests;

#[cfg(test)]
#[path = "pointer_input_tests.rs"]
mod pointer_input_tests;
