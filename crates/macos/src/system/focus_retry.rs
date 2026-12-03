use agent_desktop_core::{AdapterError, Deadline, DeliverySemantics};
use std::time::{Duration, Instant};

pub(crate) const VERIFY_LIMIT: Duration = Duration::from_millis(500);
pub(crate) const RETRY_ACTIVATION_AFTER: Duration = Duration::from_millis(100);

/// Activates until the target proves frontmost. A rejection explicitly marked retryable is a
/// transient activation-context refusal, so it costs one activation slot but does not end the wait.
pub(crate) fn focus_until(
    deadline: Deadline,
    mut is_frontmost: impl FnMut() -> Result<bool, AdapterError>,
    mut activate: impl FnMut() -> Result<bool, AdapterError>,
) -> Result<bool, AdapterError> {
    if is_frontmost().map_err(before_activation)? {
        return Ok(false);
    }
    let mut delivered = false;
    let mut next_activation = Instant::now();
    let local_deadline = Instant::now() + VERIFY_LIMIT;
    loop {
        if Instant::now() >= next_activation {
            match activate() {
                Ok(activated) => delivered |= activated,
                Err(error) if error.is_explicitly_retryable() => {}
                Err(error) => {
                    return Err(if delivered {
                        after_delivery(error)
                    } else {
                        error
                    });
                }
            }
            next_activation += RETRY_ACTIVATION_AFTER;
        }
        match is_frontmost() {
            Ok(true) => return Ok(delivered),
            Ok(false) => {}
            Err(error) => {
                return Err(if delivered {
                    after_delivery(error)
                } else {
                    error
                });
            }
        }
        if Instant::now() >= local_deadline || deadline.is_expired() {
            let error = AdapterError::timeout("Application did not become frontmost")
                .with_details(serde_json::json!({ "kind": "focus_verification", "physical_delivery_started": false }));
            return Err(if delivered {
                after_delivery(error)
            } else {
                error
            });
        }
        std::thread::sleep(deadline.remaining_slice(Duration::from_millis(5)).map_err(
            |error| {
                if delivered {
                    after_delivery(error)
                } else {
                    error
                }
            },
        )?);
    }
}

pub(crate) fn before_activation(error: AdapterError) -> AdapterError {
    error.with_disposition(DeliverySemantics::not_delivered())
}

pub(crate) fn after_delivery(error: AdapterError) -> AdapterError {
    error.with_disposition(DeliverySemantics::delivered_unverified())
}

#[cfg(test)]
#[path = "focus_retry_tests.rs"]
mod tests;
