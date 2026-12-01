use super::app_state::LegacyAppState;
use crate::storage::state_file::StateFile;
use crate::wait::deadline::sleep;
use crate::{AdapterError, AppId, AppInfo, Deadline, EngineError, PlatformAdapter, RefusalCode};
use std::sync::{Mutex, TryLockError};
use std::time::Duration;

/// Implements the desktop engine contract through a platform adapter.
pub struct LegacyEngine<A> {
    pub(super) adapter: A,
    state: Mutex<()>,
}

impl<A: PlatformAdapter + Send + Sync> LegacyEngine<A> {
    pub fn new(adapter: A) -> Self {
        Self {
            adapter,
            state: Mutex::new(()),
        }
    }

    pub(super) fn with_state<T>(
        &self,
        app: &AppId,
        deadline: Deadline,
        run: impl FnOnce(&AppInfo, &mut LegacyAppState, &StateFile) -> Result<T, EngineError>,
    ) -> Result<T, EngineError> {
        let _guard = loop {
            deadline.ensure_remaining()?;
            match self.state.try_lock() {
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
        let file = LegacyAppState::file(&live)?;
        let _file_guard = file.lock(deadline, "legacy engine state")?;
        let mut state = LegacyAppState::load(&file)?;
        run(&live, &mut state, &file)
    }

    pub(super) fn live_app(&self, app: &AppId, deadline: Deadline) -> Result<AppInfo, EngineError> {
        deadline.ensure_remaining()?;
        self.adapter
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
            .ok_or_else(|| {
                refusal(
                    RefusalCode::AppNotFound,
                    format!("Application {} is no longer running", app.name),
                )
            })
    }
}

pub(super) fn app_id(app: AppInfo) -> Result<AppId, EngineError> {
    Ok(AppId {
        pid: i32::try_from(app.pid)
            .map_err(|_| AdapterError::internal("Process id exceeds the engine's range"))?,
        bundle_id: app.bundle_id,
        name: app.name,
    })
}

pub(super) fn refusal(code: RefusalCode, message: impl Into<String>) -> EngineError {
    EngineError {
        code,
        message: message.into(),
        candidates: Vec::new(),
        details: None,
    }
}
