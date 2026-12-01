use crate::wait::deadline::sleep;
use crate::{
    AdapterError, Deadline, ErrorCode, SURFACE_RESOLUTION_TIMEOUT_KIND,
    WINDOW_INVENTORY_TIMEOUT_KIND,
};
use std::time::Duration;

const RETRY_INTERVAL: Duration = Duration::from_millis(150);

pub(super) fn until<T>(
    deadline: Deadline,
    read: impl FnMut(Deadline) -> Result<T, AdapterError>,
) -> Result<T, AdapterError> {
    until_with_retry_budget(deadline, read, |deadline, _| deadline)
}

pub(super) fn until_with_retry_budget<T>(
    mut deadline: Deadline,
    mut read: impl FnMut(Deadline) -> Result<T, AdapterError>,
    mut retry_budget: impl FnMut(Deadline, &AdapterError) -> Deadline,
) -> Result<T, AdapterError> {
    deadline.ensure_remaining()?;
    loop {
        match read(deadline) {
            Err(error) if retryable(&error) => {
                deadline = retry_budget(deadline, &error);
                sleep(deadline.remaining().min(RETRY_INTERVAL));
                if deadline.is_expired() {
                    return Err(error);
                }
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
    error.code == ErrorCode::Timeout
        && matches!(
            error
                .details
                .as_ref()
                .and_then(|details| details["kind"].as_str()),
            Some(WINDOW_INVENTORY_TIMEOUT_KIND | SURFACE_RESOLUTION_TIMEOUT_KIND)
        )
}

#[cfg(test)]
#[path = "read_retry_tests.rs"]
mod tests;
