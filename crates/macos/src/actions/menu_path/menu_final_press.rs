use super::menu_delivery::after_input;
use super::menu_path_errors as errors;
use crate::actions::chain::chain_delivery::DeliveryOutcome;
use agent_desktop_core::{AdapterError, Deadline};

/// Presses the resolved final item, preserving the evidence that resolving its ancestors already sent input.
pub(crate) fn press_final_item<T>(
    target: &T,
    segment: &str,
    input_sent: bool,
    deadline: Deadline,
    perform: impl FnOnce(&T, Deadline) -> Result<DeliveryOutcome, AdapterError>,
) -> Result<DeliveryOutcome, AdapterError> {
    let outcome = perform(target, deadline).map_err(|error| after_input(error, input_sent))?;
    if outcome.was_delivered() {
        return Ok(outcome);
    }
    Err(after_input(
        errors::press_not_supported(segment),
        input_sent,
    ))
}

#[cfg(test)]
#[path = "menu_final_press_tests.rs"]
mod tests;
