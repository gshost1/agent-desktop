//! A scroll with its area's position read before and after it, so the caller learns whether the area moved and
//! whether it reached its end on the scrolled axis.

use std::time::Duration;

use agent_desktop_core::{AdapterError, StepMechanism};

use super::scroll_signals::ScrollSignals;
const POSITION_READ_BUDGET: Duration = Duration::from_millis(250);
const LATE_MOVEMENT_READS: usize = 6;
const AFTER_READS_BUDGET: Duration = Duration::from_millis(500);

pub(crate) struct ScrollReport {
    pub(crate) mechanism: StepMechanism,
    pub(crate) verified: bool,
    pub(crate) moved: Option<bool>,
    pub(crate) at_end: Option<bool>,
}

/// Scrolls `element` and reports the position change. A physical wheel scroll
/// lands asynchronously, so a read right after it proves nothing and its
/// position stays unknown. Each position read gets a small slice of the
/// deadline, and every read after the scroll shares one bounded budget, so the
/// reads never eat the time left for the caller.
pub(crate) fn scroll_and_report(
    request: &super::scroll_request::ScrollRequest<'_>,
) -> Result<ScrollReport, AdapterError> {
    let area = super::scroll_target::scroll_area_for(
        request.element,
        request.direction,
        request.deadline,
        request.window_scroll,
    )?;
    if area.is_none() && request.window_scroll {
        return Err(super::window_scroll_unavailable());
    }
    let target = area.as_ref().unwrap_or(request.element);
    if request.policy.is_headed() {
        let (mechanism, verified) = super::ax_scroll(request, target)?;
        return Ok(ScrollReport {
            mechanism,
            verified,
            moved: None,
            at_end: None,
        });
    }
    let read_within = |budget: agent_desktop_core::Deadline| {
        super::scroll_page::capture_position(
            target,
            request.direction,
            budget.capped(POSITION_READ_BUDGET),
        )
    };
    let before = read_within(request.deadline);
    let (mechanism, verified) = super::ax_scroll(request, target)?;
    let after_budget = request.deadline.capped(AFTER_READS_BUDGET);
    let (moved, at_end) = position_after(
        before,
        || read_within(after_budget),
        || super::scroll_page::pause_for_settle(after_budget),
    );
    Ok(ScrollReport {
        mechanism,
        verified,
        moved,
        at_end,
    })
}

/// Movement and end after a scroll. An area that reads unchanged and not at
/// its end is read again a few times, because an animated page action can
/// start moving after the first read.
fn position_after(
    before: ScrollSignals,
    mut read: impl FnMut() -> ScrollSignals,
    mut pause: impl FnMut() -> bool,
) -> (Option<bool>, Option<bool>) {
    let mut after = read();
    for _ in 0..LATE_MOVEMENT_READS {
        if before.movement(after) != Some(false) || after.at_end == Some(true) || !pause() {
            break;
        }
        after = read();
    }
    (before.movement(after), after.at_end)
}

#[cfg(test)]
#[path = "scroll_report_tests.rs"]
mod tests;
