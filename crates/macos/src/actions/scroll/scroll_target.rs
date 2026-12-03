use agent_desktop_core::{AdapterError, Deadline, Direction, Rect};
use std::time::Duration;

const POSITION_PROBE_BUDGET: Duration = Duration::from_millis(250);
const CLAMPED: u8 = 0;
const UNKNOWN: u8 = 1;
const PROVEN_MOVABLE: u8 = 2;

use crate::tree::AXElement;

pub(crate) fn scroll_area_for(
    element: &AXElement,
    direction: &Direction,
    deadline: Deadline,
    window_scroll: bool,
) -> Result<Option<AXElement>, AdapterError> {
    if window_scroll
        && super::scroll_read::string(element, "AXRole", deadline)?.as_deref()
            == Some("AXScrollArea")
    {
        primary_scroll_area(element, direction, deadline)
    } else {
        super::find_scroll_area(element, deadline)
    }
}

/// The largest visibly movable scroll area on the window target's ancestor
/// chain. Only the untargeted window-scroll path may promote the target this
/// way; an explicit element or block scroll keeps its nearest scroll area.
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
            let visible = crate::tree::hit_test::visible_bounds_ax_element(&candidate, deadline)
                .ok()
                .flatten();
            let probe = deadline.capped(POSITION_PROBE_BUDGET);
            let position = super::scroll_page::capture_position(&candidate, direction, probe);
            candidates.push((candidate.clone(), candidate_rank(visible, position.at_end)));
        }
        current = super::scroll_read::element(&candidate, "AXParent", deadline)?;
    }
    let choice = choose_primary(&candidates.iter().map(|(_, rank)| *rank).collect::<Vec<_>>());
    Ok(choice.map(|index| candidates[index].0.clone()).or(first))
}

/// Converts the live evidence into the rank `choose_primary` compares: the
/// visibly clipped area and direction-specific movability. A scrollbar away
/// from the requested end is proven movable, an undecided read is unknown,
/// and a clamped read is never a candidate.
pub(crate) fn candidate_rank(visible: Option<Rect>, at_end: Option<bool>) -> (f64, u8) {
    let area = visible.map_or(0.0, |rect| rect.width * rect.height);
    let movability = match at_end {
        Some(false) => PROVEN_MOVABLE,
        None => UNKNOWN,
        Some(true) => CLAMPED,
    };
    (area, movability)
}

pub(crate) fn choose_primary(candidates: &[(f64, u8)]) -> Option<usize> {
    candidates
        .iter()
        .enumerate()
        .filter(|(_, (area, movability))| *area > 0.0 && *movability != CLAMPED)
        .max_by(
            |(left_index, (left_area, left_move)), (right_index, (right_area, right_move))| {
                left_move
                    .cmp(right_move)
                    .then(left_area.total_cmp(right_area))
                    .then(right_index.cmp(left_index))
            },
        )
        .map(|(index, _)| index)
}

#[cfg(test)]
#[path = "scroll_target_tests.rs"]
mod tests;
