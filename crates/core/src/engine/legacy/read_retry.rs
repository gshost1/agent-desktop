use crate::wait::deadline::sleep;
use crate::{
    AdapterError, Deadline, EngineError, EngineTiming, ErrorCode, RefusalCode,
    SURFACE_RESOLUTION_TIMEOUT_KIND, WINDOW_INVENTORY_TIMEOUT_KIND,
};
use std::time::Duration;

pub(super) const RETRY_INTERVAL: Duration = Duration::from_millis(150);
const CG_WORKER_SOURCE: &str = "core_graphics_worker";

pub(super) fn until<T>(
    deadline: Deadline,
    retry_phase: &'static str,
    read: impl FnMut(Deadline) -> Result<T, AdapterError>,
) -> Result<T, AdapterError> {
    until_with_retry_budget(deadline, retry_phase, read, |deadline, _| deadline)
}

pub(super) fn until_with_retry_budget<T>(
    mut deadline: Deadline,
    retry_phase: &'static str,
    mut read: impl FnMut(Deadline) -> Result<T, AdapterError>,
    mut retry_budget: impl FnMut(Deadline, &AdapterError) -> Deadline,
) -> Result<T, AdapterError> {
    deadline.ensure_remaining()?;
    let mut result = read(deadline);
    loop {
        match result {
            Err(error) if retryable(&error) => {
                deadline = retry_budget(deadline, &error);
                sleep(deadline.remaining().min(RETRY_INTERVAL));
                if deadline.is_expired() {
                    return Err(error);
                }
                let _timing = EngineTiming::start(retry_phase, deadline);
                result = read(deadline);
            }
            result => return result,
        }
    }
}

pub(super) fn retryable(error: &AdapterError) -> bool {
    error.is_explicitly_retryable()
        || window_pending_timeout(error)
        || matches!(
            error
                .details
                .as_ref()
                .and_then(|details| details["kind"].as_str()),
            Some("surface_array_incomplete" | "global_window_inventory_unstable")
        )
}

pub(super) fn window_pending_timeout(error: &AdapterError) -> bool {
    matches!(
        timeout_kind(error),
        Some(WINDOW_INVENTORY_TIMEOUT_KIND | SURFACE_RESOLUTION_TIMEOUT_KIND)
    )
}

pub(super) fn timeout_kind(error: &AdapterError) -> Option<&str> {
    if error.code != ErrorCode::Timeout {
        return None;
    }
    error.details.as_ref()?.get("kind")?.as_str()
}

pub(super) fn cg_stalled(error: &EngineError) -> bool {
    error.code == RefusalCode::Timeout && cg_worker_details(error.details.as_ref())
}

pub(super) fn stop_on_cg_stall(budget: Deadline, error: &AdapterError) -> Deadline {
    if cg_stalled_adapter(error) {
        budget.capped(Duration::ZERO)
    } else {
        budget
    }
}

pub(super) fn cg_stalled_adapter(error: &AdapterError) -> bool {
    error.code == ErrorCode::Timeout && cg_worker_details(error.details.as_ref())
}

fn cg_worker_details(details: Option<&serde_json::Value>) -> bool {
    details.is_some_and(|details| {
        details["kind"] == WINDOW_INVENTORY_TIMEOUT_KIND && details["source"] == CG_WORKER_SOURCE
    })
}

#[cfg(test)]
#[path = "read_retry_tests.rs"]
mod tests;
