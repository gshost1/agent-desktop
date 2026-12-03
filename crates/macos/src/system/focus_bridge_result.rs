use agent_desktop_core::{AdapterError, DeliverySemantics, ErrorCode};

#[repr(C)]
pub(crate) struct ActivationResult {
    pub(crate) status: u8,
    pub(crate) delivery_started: u8,
}

pub(crate) fn finish_activation(
    result: ActivationResult,
    failure: Option<AdapterError>,
) -> Result<bool, AdapterError> {
    if let Some(error) = failure {
        return Err(error.with_disposition(DeliverySemantics::not_delivered()));
    }
    let disposition = if result.delivery_started != 0 {
        DeliverySemantics::uncertain()
    } else {
        DeliverySemantics::not_delivered()
    };
    match result.status {
        0 => Ok(result.delivery_started != 0),
        1 | 5 => Err(AdapterError::stale_ref_because(
            "Target application changed before activation",
        )
        .with_disposition(disposition)),
        2 => Err(AdapterError::new(
            ErrorCode::ActionFailed,
            "macOS did not accept the application activation request",
        )
        .with_details(serde_json::json!({
            "kind": "activation_rejected",
            "retryable": true,
        }))
        .with_disposition(DeliverySemantics::not_delivered())),
        status => Err(AdapterError::new(
            ErrorCode::AppUnresponsive,
            "The macOS AppKit bridge failed during application activation",
        )
        .with_details(serde_json::json!({
            "kind": "appkit_bridge", "operation": "activation", "status": status,
        }))
        .with_disposition(disposition)),
    }
}

#[cfg(test)]
#[path = "focus_bridge_result_tests.rs"]
mod tests;
