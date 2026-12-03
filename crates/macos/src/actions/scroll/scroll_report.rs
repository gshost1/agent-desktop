//! A scroll with its area's position read before and after it, so the caller learns whether the area moved and
//! whether it reached its end on the scrolled axis.

use std::time::Duration;

use agent_desktop_core::{AdapterError, Deadline, Direction, InteractionPolicy, StepMechanism};

use super::scroll_signals::ScrollSignals;
use crate::tree::AXElement;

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
    element: &AXElement,
    direction: &Direction,
    amount: u32,
    policy: InteractionPolicy,
    deadline: Deadline,
    window_scroll: bool,
) -> Result<ScrollReport, AdapterError> {
    if policy.is_headed() {
        let (mechanism, verified) =
            super::ax_scroll(element, direction, amount, policy, deadline, window_scroll)?;
        return Ok(ScrollReport {
            mechanism,
            verified,
            moved: None,
            at_end: None,
        });
    }
    let area = super::scroll_target::scroll_area_for(element, direction, deadline, window_scroll)?;
    let target = area.as_ref().unwrap_or(element);
    let read_within = |budget: Deadline| {
        super::scroll_page::capture_position(target, direction, budget.capped(POSITION_READ_BUDGET))
    };
    let before = read_within(deadline);
    let (mechanism, verified) =
        super::ax_scroll(element, direction, amount, policy, deadline, window_scroll)?;
    let after_budget = deadline.capped(AFTER_READS_BUDGET);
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
