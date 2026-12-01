use super::legacy_engine::refusal;
use crate::{AdapterError, AppId, AppInfo, Deadline, EngineError, PlatformAdapter, RefusalCode};
use std::time::Duration;

pub(super) struct LiveApp {
    pub(super) info: AppInfo,
    pub(super) id: AppId,
}

impl LiveApp {
    pub(super) fn new(info: AppInfo, started_ms: u64) -> Result<Self, EngineError> {
        let id = AppId {
            pid: i32::try_from(info.pid)
                .map_err(|_| AdapterError::internal("Process id exceeds the engine's range"))?,
            bundle_id: info.bundle_id.clone(),
            name: info.name.clone(),
            started_ms,
        };
        Ok(Self { info, id })
    }

    pub(super) fn verify(
        &self,
        adapter: &dyn PlatformAdapter,
        deadline: Deadline,
    ) -> Result<(), EngineError> {
        if started_ms(adapter, &self.info, deadline)? == self.id.started_ms {
            Ok(())
        } else {
            Err(not_running(&self.id.name))
        }
    }
}

pub(super) fn before_verification(deadline: Deadline) -> Deadline {
    let remaining = deadline.remaining();
    deadline.capped(remaining - Duration::from_millis(25).min(remaining / 4))
}

pub(super) fn started_ms(
    adapter: &dyn PlatformAdapter,
    info: &AppInfo,
    deadline: Deadline,
) -> Result<u64, EngineError> {
    deadline.ensure_remaining()?;
    adapter
        .process_started_ms(info.pid, deadline)?
        .ok_or_else(|| not_running(&info.name))
}

pub(super) fn not_running(name: &str) -> EngineError {
    refusal(
        RefusalCode::AppNotFound,
        format!("Application {name} is no longer running"),
    )
}
