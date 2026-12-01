use super::legacy_engine::refusal;
use crate::{
    ActionResult, AdapterError, Delivery, DeliverySemantics, EngineAction, EngineError, ErrorCode,
    RefusalCode,
};

pub(super) fn pointer_required(verb: &str) -> EngineError {
    pointer_permission(format!("{verb} moves the real pointer"))
}

fn pointer_permission(message: impl Into<String>) -> EngineError {
    EngineError {
        details: Some(serde_json::json!({ "needs": "pointer" })),
        ..refusal(RefusalCode::PolicyDenied, message)
    }
}

pub(super) fn pointer_policy_refusal(
    action: &EngineAction,
    error: &AdapterError,
) -> Option<EngineError> {
    if error.disposition != DeliverySemantics::NotDelivered {
        return None;
    }
    match action {
        EngineAction::Click { .. } if error.is_pointer_policy_denial() => {
            Some(pointer_required("click"))
        }
        EngineAction::Type { .. } | EngineAction::Press { .. }
            if error.is_focus_fallback_denial() =>
        {
            Some(pointer_permission(error.message.clone()))
        }
        _ => None,
    }
}

pub(super) fn result(
    app: &str,
    result: Result<ActionResult, AdapterError>,
) -> Result<Delivery, EngineError> {
    match result {
        Ok(result) => Ok(delivery(&result)),
        Err(error) if error.disposition == DeliverySemantics::NotDelivered => {
            Err(adapter_refusal(app, error))
        }
        Err(error) => Ok(uncertain(adapter_refusal(app, error))),
    }
}

fn focus_refusal(app: &str, error: AdapterError) -> EngineError {
    EngineError {
        code: RefusalCode::ActionFailed,
        message: format!("could not confirm {app} has keyboard focus, so no key was sent"),
        ..error.into()
    }
}

fn is_unsent_focus_refusal(error: &AdapterError) -> bool {
    error.disposition == DeliverySemantics::NotDelivered
        && error.details.as_ref().is_some_and(|details| {
            details["cause"].as_str() == Some("exact_window_focus_unconfirmed")
                || (error.code == ErrorCode::ActionFailed
                    && details["physical_delivery_started"].as_bool() == Some(false)
                    && error.message
                        == "Application has no verified focused element for keyboard delivery")
        })
}

pub(super) fn adapter_refusal(app: &str, error: AdapterError) -> EngineError {
    if is_unsent_focus_refusal(&error) {
        return focus_refusal(app, error);
    }
    let mut error = EngineError::from(error);
    match error
        .details
        .as_ref()
        .and_then(|details| details.get("kind"))
        .and_then(serde_json::Value::as_str)
    {
        Some("menu_path_not_found") => error.code = RefusalCode::MenuPathNotFound,
        Some("target_disabled") => error.code = RefusalCode::ElementDisabled,
        Some("menu_path_ambiguous" | "text_ambiguous") => error.code = RefusalCode::LocateAmbiguous,
        Some("text_not_found") => error.code = RefusalCode::LocateNotFound,
        _ => {}
    }
    error
}

fn delivery(result: &ActionResult) -> Delivery {
    let signal = || {
        result
            .steps
            .iter()
            .rev()
            .find(|step| step.verified() == Some(true))
            .map_or_else(|| result.action.clone(), |step| step.label().to_owned())
    };
    match result.disposition() {
        DeliverySemantics::DeliveredVerified => Delivery::Verified { signal: signal() },
        DeliverySemantics::DeliveredUnverified => Delivery::Delivered,
        DeliverySemantics::NotDelivered => Delivery::NotDelivered { signal: signal() },
        DeliverySemantics::DeliveryUncertain | DeliverySemantics::Unknown => uncertain(refusal(
            RefusalCode::ActionFailed,
            format!("Delivery of {} could not be established", result.action),
        )),
    }
}

pub(super) fn uncertain(error: EngineError) -> Delivery {
    Delivery::Uncertain {
        code: error.code,
        message: error.message,
    }
}
