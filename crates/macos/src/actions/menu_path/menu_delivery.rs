use agent_desktop_core::{AdapterError, DeliverySemantics};

/// Reclassifies a failure once menu input has been sent. A lookup can still prove that its own later input
/// was not sent, but it cannot prove that the menu interaction as a whole left the application untouched.
pub(crate) fn after_input(error: AdapterError, input_sent: bool) -> AdapterError {
    if input_sent
        && matches!(
            error.disposition,
            DeliverySemantics::Unknown | DeliverySemantics::NotDelivered
        )
    {
        error.with_disposition(DeliverySemantics::uncertain())
    } else {
        error
    }
}
