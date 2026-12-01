use crate::wait::deadline::sleep;
use crate::{AdapterError, Deadline, ErrorCode};
use std::time::Duration;

const RETRY_INTERVAL: Duration = Duration::from_millis(150);

pub(super) fn until<T>(
    deadline: Deadline,
    mut read: impl FnMut(Deadline) -> Result<T, AdapterError>,
) -> Result<T, AdapterError> {
    deadline.ensure_remaining()?;
    loop {
        match read(deadline) {
            Err(error) if retryable(&error) => {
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
        || coregraphics_inventory_timeout(error)
        || matches!(
            error
                .details
                .as_ref()
                .and_then(|details| details["kind"].as_str()),
            Some("surface_array_incomplete" | "global_window_inventory_unstable")
        )
}

pub(super) fn coregraphics_inventory_timeout(error: &AdapterError) -> bool {
    error.code == ErrorCode::Timeout
        && matches!(
            error.message.as_str(),
            "CoreGraphics window inventory timed out"
                | "CoreGraphics window inventory deadline elapsed before any capture attempt"
        )
}

#[cfg(test)]
#[path = "read_retry_tests.rs"]
mod tests;
