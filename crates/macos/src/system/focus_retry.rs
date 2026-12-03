use agent_desktop_core::{AdapterError, Deadline, DeliverySemantics};
use std::time::{Duration, Instant};

pub(crate) const RETRY_ACTIVATION_AFTER: Duration = Duration::from_millis(100);

trait FocusClock {
    fn now(&mut self) -> Instant;
    fn sleep(&mut self, duration: Duration);
}

struct SystemFocusClock;

impl FocusClock for SystemFocusClock {
    fn now(&mut self) -> Instant {
        Instant::now()
    }

    fn sleep(&mut self, duration: Duration) {
        std::thread::sleep(duration);
    }
}

/// Activates until the target proves frontmost. A rejection explicitly marked retryable is a
/// transient activation-context refusal, so it costs one activation slot but does not end the wait.
pub(crate) fn focus_until(
    deadline: Deadline,
    is_frontmost: impl FnMut() -> Result<bool, AdapterError>,
    activate: impl FnMut() -> Result<bool, AdapterError>,
) -> Result<bool, AdapterError> {
    let mut clock = SystemFocusClock;
    focus_until_with_clock(deadline, is_frontmost, activate, &mut clock)
}

fn focus_until_with_clock(
    deadline: Deadline,
    mut is_frontmost: impl FnMut() -> Result<bool, AdapterError>,
    mut activate: impl FnMut() -> Result<bool, AdapterError>,
    clock: &mut impl FocusClock,
) -> Result<bool, AdapterError> {
    if is_frontmost().map_err(before_activation)? {
        return Ok(false);
    }
    let retry_deadline = clock
        .now()
        .checked_add(deadline.remaining())
        .ok_or_else(|| AdapterError::internal("Focus verification deadline is out of range"))?;
    let mut delivered = false;
    let mut next_activation = clock.now();
    loop {
        if clock.now() >= retry_deadline {
            return Err(verification_timeout(delivered));
        }
        if clock.now() >= next_activation {
            match activate() {
                Ok(activated) => delivered |= activated,
                Err(error) if error.is_explicitly_retryable() => {}
                Err(error) => return Err(delivery_error(error, delivered)),
            }
            next_activation = clock
                .now()
                .checked_add(RETRY_ACTIVATION_AFTER)
                .unwrap_or(retry_deadline);
        }
        match is_frontmost() {
            Ok(true) => return Ok(delivered),
            Ok(false) => {}
            Err(error) => return Err(delivery_error(error, delivered)),
        }
        let now = clock.now();
        if now >= retry_deadline {
            return Err(verification_timeout(delivered));
        }
        clock.sleep(
            retry_deadline
                .min(next_activation)
                .saturating_duration_since(now),
        );
    }
}

fn verification_timeout(delivered: bool) -> AdapterError {
    delivery_error(
        AdapterError::timeout("Application did not become frontmost").with_details(
            serde_json::json!({ "kind": "focus_verification", "physical_delivery_started": false }),
        ),
        delivered,
    )
}

fn delivery_error(error: AdapterError, delivered: bool) -> AdapterError {
    if delivered {
        after_delivery(error)
    } else {
        error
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
