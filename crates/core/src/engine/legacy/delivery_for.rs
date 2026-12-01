use super::legacy_engine::refusal;
use crate::{ActionResult, AdapterError, Delivery, DeliverySemantics, EngineError, RefusalCode};

pub(super) fn result(
    app: &str,
    result: Result<ActionResult, AdapterError>,
) -> Result<Delivery, EngineError> {
    match result {
        Ok(result) => Ok(delivery(&result)),
        Err(error) if is_exact_focus_refusal(&error) => Err(focus_refusal(app, error)),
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

fn is_exact_focus_refusal(error: &AdapterError) -> bool {
    error
        .details
        .as_ref()
        .and_then(|details| details.get("cause"))
        .and_then(serde_json::Value::as_str)
        == Some("exact_window_focus_unconfirmed")
}

pub(super) fn adapter_refusal(app: &str, error: AdapterError) -> EngineError {
    if is_exact_focus_refusal(&error) {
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
