use agent_desktop_core::{AdapterError, Deadline, Direction, Rect};
use std::collections::VecDeque;
use std::time::Duration;

const POSITION_PROBE_BUDGET: Duration = Duration::from_millis(250);
const MAX_WINDOW_SCAN_NODES: usize = 1_024;
const MAX_WINDOW_SCAN_DEPTH: usize = 16;
const MAX_WINDOW_ANCESTORS: usize = 64;
const CLAMPED: u8 = 0;
const UNKNOWN: u8 = 1;
const PROVEN_MOVABLE: u8 = 2;
const SCAN_PRUNE_ROLES: &[&str] = &[
    "AXBrowser",
    "AXCollection",
    "AXGrid",
    "AXList",
    "AXOutline",
    "AXOutlineRow",
    "AXRow",
    "AXTable",
    "AXTableRow",
    "AXWebArea",
];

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

/// The largest visibly movable outer scroll area anywhere in the window that holds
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
            let role = super::scroll_read::string(candidate, "AXRole", deadline)?;
            Ok(scan_decision(role.as_deref()))
        },
    )?;
    Ok(select_primary(
        areas,
        |area| {
            crate::tree::hit_test::visible_bounds_ax_element(area, deadline)
                .ok()
                .flatten()
        },
        |area| movability_at_end(area, direction, deadline),
    ))
}

fn window_root(element: &AXElement, deadline: Deadline) -> Result<AXElement, AdapterError> {
    let mut current = element.clone();
    for _ in 0..MAX_WINDOW_ANCESTORS {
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

/// Direction-specific end evidence for target selection. The scrollbar value is
/// enough when the axis has one, and costs two reads; only a barless area falls
/// back to its content-fit geometry. Read failures stay unknown rather than clamped.
fn movability_at_end(area: &AXElement, direction: &Direction, deadline: Deadline) -> Option<bool> {
    let probe = deadline.capped(POSITION_PROBE_BUDGET);
    decide_movability(
        area,
        direction,
        |area, attribute| super::scroll_read::element(area, attribute, probe).map_err(|_| ()),
        |bar| super::scroll_read::number(bar, "AXValue", probe).map_err(|_| ()),
        |area| super::scroll_page::unbarred_at_end(area, direction, probe),
    )
}

/// The movability decision behind `movability_at_end`, with the accessibility
/// reads supplied by the caller. A present bar whose value reads is decisive;
/// a present bar whose value is missing or unreadable stays unknown; only a
/// missing bar falls back to the area's barless evidence.
fn decide_movability<T, R, V, U>(
    area: &T,
    direction: &Direction,
    mut read_bar: R,
    mut read_value: V,
    unbarred: U,
) -> Option<bool>
where
    R: FnMut(&T, &str) -> Result<Option<T>, ()>,
    V: FnMut(&T) -> Result<Option<f64>, ()>,
    U: FnOnce(&T) -> Option<bool>,
{
    let attribute = match direction {
        Direction::Up | Direction::Down => "AXVerticalScrollBar",
        Direction::Left | Direction::Right => "AXHorizontalScrollBar",
    };
    match read_bar(area, attribute) {
        Ok(Some(bar)) => match read_value(&bar) {
            Ok(value) => super::scroll_page::area_at_end(Some(value), direction, || None),
            Err(_) => None,
        },
        Ok(None) => unbarred(area),
        Err(_) => None,
    }
}

fn scan_decision(role: Option<&str>) -> (bool, bool) {
    let scroll_area = role == Some("AXScrollArea");
    let dense_content = role.is_some_and(|role| SCAN_PRUNE_ROLES.contains(&role));
    (scroll_area, !dense_content)
}

/// A breadth-first scan of one live tree. Breadth-first order keeps large
/// clamped content subtrees from hiding later sibling scroll areas behind the
/// scan bound. `inspect` answers whether a node is a candidate and whether its
/// children may be scanned. Candidates still descend: a clamped outer scroll
/// area can hold a movable nested area behind a group, while dense collections
/// decline descent so their rows are never enumerated.
pub(crate) fn scan_tree<T, C, I>(
    root: &T,
    limit: usize,
    mut children: C,
    mut inspect: I,
) -> Result<Vec<T>, AdapterError>
where
    T: Clone,
    C: FnMut(&T) -> Result<Vec<T>, AdapterError>,
    I: FnMut(&T) -> Result<(bool, bool), AdapterError>,
{
    let mut pending = VecDeque::from([(root.clone(), 0_usize)]);
    let mut found = Vec::new();
    let mut visited = 0_usize;
    while let Some((node, depth)) = pending.pop_front() {
        if visited >= limit {
            break;
        }
        visited += 1;
        let (candidate, descend) = inspect(&node)?;
        if candidate {
            found.push(node.clone());
        }
        if descend && depth < MAX_WINDOW_SCAN_DEPTH {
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

pub(crate) fn select_primary<T, V, M>(areas: Vec<T>, mut visible: V, mut at_end: M) -> Option<T>
where
    V: FnMut(&T) -> Option<Rect>,
    M: FnMut(&T) -> Option<bool>,
{
    let candidates = areas
        .into_iter()
        .map(|area| {
            let rank = candidate_rank(visible(&area), at_end(&area));
            (area, rank)
        })
        .collect::<Vec<_>>();
    let choice = choose_primary(&candidates.iter().map(|(_, rank)| *rank).collect::<Vec<_>>());
    choice.and_then(|index| candidates.into_iter().nth(index).map(|(area, _)| area))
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
