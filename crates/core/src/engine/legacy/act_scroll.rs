use super::{delivery_for, live_app::LiveApp};
use crate::{
    ActionRequest, ActionResult, AdapterError, Deadline, Delivery, DeliverySemantics, EngineError,
    PlatformAdapter, Readback, SCROLL_ACTION_UNAVAILABLE_KIND,
};

pub(super) fn scroll_block(
    adapter: &dyn PlatformAdapter,
    live: &LiveApp,
    target: super::scroll_target::ScrollDispatch<'_>,
    request: ActionRequest,
    deadline: Deadline,
) -> Result<(Delivery, Option<ScrollPosition>), EngineError> {
    let lease = crate::ref_action::ref_action_wait::acquire_lease(adapter, deadline)?;
    live.verify(adapter, lease.deadline())?;
    let handle = adapter
        .resolve_element_strict(target.entry, lease.deadline())
        .map_err(|error| delivery_for::adapter_refusal(&live.info.name, error))?;
    lease.deadline().ensure_remaining()?;
    let request = request.with_timeout_ms(Some(lease.deadline().remaining_ms()));
    let result = if target.window {
        adapter.execute_window_scroll(&handle, request, &lease)
    } else {
        adapter.execute_action(&handle, request, &lease)
    };
    scroll_delivery(&live.info.name, result)
}

/// A scroll's delivery and position. A page scroll the area refused because it already sits at its end is no
/// failure for the caller: nothing was sent, and the readback says the end is reached.
pub(super) fn scroll_delivery(
    app: &str,
    result: Result<ActionResult, AdapterError>,
) -> Result<(Delivery, Option<ScrollPosition>), EngineError> {
    if let Err(error) = &result
        && error.disposition == DeliverySemantics::NotDelivered
        && error
            .details
            .as_ref()
            .is_some_and(|details| details["kind"] == SCROLL_ACTION_UNAVAILABLE_KIND)
    {
        return Ok((
            Delivery::NotDelivered {
                signal: "scroll_area_at_end".into(),
            },
            Some((Some(false), Some(true))),
        ));
    }
    let position = result.as_ref().ok().and_then(ActionResult::scroll_position);
    Ok((delivery_for::result(app, result)?, position))
}

type ScrollPosition = (Option<bool>, Option<bool>);

/// What a scroll showed: an area that did not move is taken to be at its end unless the platform said otherwise,
/// and an area whose movement is unknown reports only a known end.
pub(super) fn scroll_readback((moved, at_end): ScrollPosition) -> Option<Readback> {
    match (moved, at_end) {
        (Some(moved), at_end) => Some(Readback::Scroll {
            moved,
            at_end: at_end.unwrap_or(!moved),
        }),
        (None, Some(true)) => Some(Readback::Scroll {
            moved: false,
            at_end: true,
        }),
        (None, _) => None,
    }
}
