//! A scroll with its area's position read before and after it, so the caller learns whether the area moved and
//! whether it reached its end on the scrolled axis.

use agent_desktop_core::{AdapterError, Deadline, Direction, InteractionPolicy, StepMechanism};

use crate::tree::AXElement;

pub(crate) struct ScrollReport {
    pub(crate) mechanism: StepMechanism,
    pub(crate) verified: bool,
    pub(crate) moved: Option<bool>,
    pub(crate) at_end: Option<bool>,
}

/// Scrolls `element` and reports the position change. A physical wheel scroll
/// lands asynchronously, so a read right after it proves nothing and its
/// position stays unknown.
pub(crate) fn scroll_and_report(
    element: &AXElement,
    direction: &Direction,
    amount: u32,
    policy: InteractionPolicy,
    deadline: Deadline,
) -> Result<ScrollReport, AdapterError> {
    if policy.is_headed() {
        let (mechanism, verified) = super::ax_scroll(element, direction, amount, policy, deadline)?;
        return Ok(ScrollReport {
            mechanism,
            verified,
            moved: None,
            at_end: None,
        });
    }
    let area = super::find_scroll_area(element, deadline)?;
    let target = area.as_ref().unwrap_or(element);
    let before = super::scroll_page::capture_position(target, direction, deadline);
    let (mechanism, verified) = super::ax_scroll(element, direction, amount, policy, deadline)?;
    let after = super::scroll_page::capture_position(target, direction, deadline);
    Ok(ScrollReport {
        mechanism,
        verified,
        moved: before.movement(after),
        at_end: after.at_end,
    })
}
