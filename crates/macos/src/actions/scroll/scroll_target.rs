use agent_desktop_core::{AdapterError, Deadline, Direction};
use std::time::Duration;

const POSITION_PROBE_BUDGET: Duration = Duration::from_millis(250);

use crate::tree::AXElement;

pub(crate) fn scroll_area_for(
    element: &AXElement,
    direction: &Direction,
    deadline: Deadline,
) -> Result<Option<AXElement>, AdapterError> {
    if super::scroll_read::string(element, "AXRole", deadline)?.as_deref() == Some("AXScrollArea") {
        primary_scroll_area(element, direction, deadline)
    } else {
        super::find_scroll_area(element, deadline)
    }
}

/// The largest scroll area on the target's ancestor chain that has not shown
/// itself clamped in the requested direction. The nearest area is the right
/// target for a control inside an explicit scroller, but a window-level scroll
/// can resolve to a small nested area; continuing up the chain lets the
/// window's primary container win when the nested one is inert or at its end.
pub(crate) fn primary_scroll_area(
    element: &AXElement,
    direction: &Direction,
    deadline: Deadline,
) -> Result<Option<AXElement>, AdapterError> {
    let mut current = Some(element.clone());
    let mut first = None;
    let mut candidates = Vec::new();
    for _ in 0..=5 {
        let Some(candidate) = current else {
            break;
        };
        if super::scroll_read::string(&candidate, "AXRole", deadline)?.as_deref()
            == Some("AXScrollArea")
        {
            first.get_or_insert_with(|| candidate.clone());
            let frame = super::scroll_frames::read_frame(&candidate, deadline)
                .ok()
                .flatten();
            let area = frame.map_or(0.0, |frame| frame.width * frame.height);
            let probe = deadline.capped(POSITION_PROBE_BUDGET);
            let position = super::scroll_page::capture_position(&candidate, direction, probe);
            candidates.push((candidate.clone(), area, position.at_end != Some(true)));
        }
        current = super::scroll_read::element(&candidate, "AXParent", deadline)?;
    }
    let choice = choose_primary(
        &candidates
            .iter()
            .map(|(_, area, movable)| (*area, *movable))
            .collect::<Vec<_>>(),
    );
    Ok(choice.map(|index| candidates[index].0.clone()).or(first))
}

pub(crate) fn choose_primary(candidates: &[(f64, bool)]) -> Option<usize> {
    candidates
        .iter()
        .enumerate()
        .filter(|(_, (area, movable))| *area > 0.0 && *movable)
        .max_by(|(left_index, (left, _)), (right_index, (right, _))| {
            left.total_cmp(right).then(right_index.cmp(left_index))
        })
        .map(|(index, _)| index)
}

#[cfg(test)]
#[path = "scroll_target_tests.rs"]
mod tests;
