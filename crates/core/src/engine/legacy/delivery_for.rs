use super::legacy_engine::refusal;
use crate::{ActionResult, AdapterError, Delivery, DeliverySemantics, EngineError, RefusalCode};

pub(super) fn result(result: Result<ActionResult, AdapterError>) -> Result<Delivery, EngineError> {
    match result {
        Ok(result) => Ok(delivery(&result)),
        Err(error) if error.disposition == DeliverySemantics::NotDelivered => Err(error.into()),
        Err(error) => Ok(uncertain(error.into())),
    }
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
