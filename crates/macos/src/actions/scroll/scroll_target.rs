use agent_desktop_core::{AdapterError, Deadline, Direction, Rect};
use std::collections::VecDeque;
use std::time::Duration;

const POSITION_PROBE_BUDGET: Duration = Duration::from_millis(250);
const MAX_WINDOW_SCAN_NODES: usize = 1_024;
const MAX_WINDOW_SCAN_DEPTH: usize = 16;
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
    if window_scroll {
        primary_scroll_area(element, direction, deadline)
    } else {
        super::find_scroll_area(element, deadline)
    }
}

/// The largest visibly movable scroll area anywhere in the window that holds
/// the seed core resolved. Only the untargeted window-scroll path may promote
/// the target this way; an explicit element or block scroll keeps its nearest
/// scroll area.
pub(crate) fn primary_scroll_area(
    element: &AXElement,
    direction: &Direction,
    deadline: Deadline,
) -> Result<Option<AXElement>, AdapterError> {
    let root = window_root(element, deadline)?;
    let areas = scan_tree(
        &root,
        MAX_WINDOW_SCAN_NODES,
        |candidate| super::scroll_read::children_up_to(candidate, 128, deadline),
        |candidate| {
            Ok(
                super::scroll_read::string(candidate, "AXRole", deadline)?.as_deref()
                    == Some("AXScrollArea"),
            )
        },
    )?;
    let mut candidates = Vec::new();
    for area in areas {
        let visible = crate::tree::hit_test::visible_bounds_ax_element(&area, deadline)
            .ok()
            .flatten();
        let probe = deadline.capped(POSITION_PROBE_BUDGET);
        let position = super::scroll_page::capture_position(&area, direction, probe);
        candidates.push((area, candidate_rank(visible, position.at_end)));
    }
    let choice = choose_primary(&candidates.iter().map(|(_, rank)| *rank).collect::<Vec<_>>());
    Ok(choice.map(|index| candidates[index].0.clone()))
}

fn window_root(element: &AXElement, deadline: Deadline) -> Result<AXElement, AdapterError> {
    let mut current = element.clone();
    for _ in 0..=12 {
        if matches!(
            super::scroll_read::string(&current, "AXRole", deadline)?.as_deref(),
            Some("AXWindow" | "AXSheet" | "AXDrawer" | "AXPopover")
        ) {
            return Ok(current);
        }
        let Some(parent) = super::scroll_read::element(&current, "AXParent", deadline)? else {
            break;
        };
        if crate::tree::same_element(&parent, &current) {
            break;
        }
        current = parent;
    }
    Ok(current)
}

/// A breadth-first scan of one live tree. Breadth-first order keeps large
/// clamped content subtrees from hiding later sibling scroll areas behind the
/// scan bound.
pub(crate) fn scan_tree<T, C, I>(
    root: &T,
    limit: usize,
    mut children: C,
    mut is_candidate: I,
) -> Result<Vec<T>, AdapterError>
where
    T: Clone,
    C: FnMut(&T) -> Result<Vec<T>, AdapterError>,
    I: FnMut(&T) -> Result<bool, AdapterError>,
{
    let mut pending = VecDeque::from([(root.clone(), 0_usize)]);
    let mut found = Vec::new();
    let mut visited = 0_usize;
    while let Some((node, depth)) = pending.pop_front() {
        if visited >= limit {
            break;
        }
        visited += 1;
        if is_candidate(&node)? {
            found.push(node.clone());
        }
        if depth < MAX_WINDOW_SCAN_DEPTH {
            for child in children(&node)? {
                pending.push_back((child, depth + 1));
            }
        }
    }
    Ok(found)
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
