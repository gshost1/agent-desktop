use super::menu_close_deadline::close_deadline;
use super::menu_level::{MenuLevel, submenu_of};
use super::menu_open_outcome::OpenOutcome;
use super::menu_open_state::{self, MenuOpenState};
use super::menu_open_wait::{OPEN_POLL, OPEN_WAIT, OpenTarget, wait_for_open};
use super::menu_path_errors as errors;
use super::menu_segment_walk::{SegmentLevel, walk_path};
use super::menu_segment_walk_outcome::SegmentWalkOutcome;
use crate::actions::ax_helpers::try_ax_action_or_err;
use crate::tree::{AXElement, properties::element::element_for_pid, surface_read};
use agent_desktop_core::{AdapterError, Deadline, DeliverySemantics};
use std::time::Instant;

/// The item a menu path ends at, the menu-bar item the walk opened, and whether any opener sent input.
pub(crate) struct ResolvedMenuPath {
    pub(crate) target: AXElement,
    pub(crate) opened: Option<AXElement>,
    pub(crate) input_sent: bool,
}

/// Resolves every segment before the target item is pressed. On a refusal, a menu the walk opened is closed again.
pub(crate) fn resolve(
    pid: i32,
    segments: &[String],
    deadline: Deadline,
) -> Result<ResolvedMenuPath, AdapterError> {
    let mut opened = None;
    let result = walk(pid, segments, deadline, &mut opened);
    if result.is_err() {
        close(opened.as_ref());
    }
    result
        .map(|walked| ResolvedMenuPath {
            target: walked.target,
            opened,
            input_sent: walked.input_sent,
        })
        .map_err(resolution_error)
}

/// A read error that reaches resolution without a delivery disposition did not itself send input. Errors
/// after an opener press already carry `delivery_uncertain` from the segment walk and are preserved.
fn resolution_error(error: AdapterError) -> AdapterError {
    if error.disposition == DeliverySemantics::unknown() {
        error.with_disposition(DeliverySemantics::not_delivered())
    } else {
        error
    }
}

fn walk(
    pid: i32,
    segments: &[String],
    deadline: Deadline,
    opened: &mut Option<AXElement>,
) -> Result<SegmentWalkOutcome<AXElement>, AdapterError> {
    let Some(first) = segments.first() else {
        return Err(errors::empty_path());
    };
    let app = element_for_pid(pid);
    let Some(menubar) = surface_read::element(&app, "AXMenuBar", until(deadline))? else {
        return Err(errors::segment_missing(0, first, &[]));
    };
    let bar = MenuLevel::read(&menubar, "AXMenuBarItem", until(deadline))?;
    let bar = SegmentLevel {
        items: bar.items,
        titles: bar.titles,
        enabled: bar.enabled,
    };
    walk_path(
        bar,
        segments,
        |item, parent_index| open_level(item, parent_index, deadline, opened),
        |item, segment| reread_after_open(item, segment, deadline),
    )
}

fn read_level(
    item: &AXElement,
    deadline: Deadline,
) -> Result<SegmentLevel<AXElement>, AdapterError> {
    let level = match submenu_of(item, until(deadline))? {
        Some(menu) => MenuLevel::read(&menu, "AXMenuItem", until(deadline))?,
        None => MenuLevel {
            items: Vec::new(),
            titles: Vec::new(),
            enabled: Vec::new(),
        },
    };
    Ok(SegmentLevel {
        items: level.items,
        titles: level.titles,
        enabled: level.enabled,
    })
}

fn open_level(
    item: &AXElement,
    parent_index: usize,
    deadline: Deadline,
    opened: &mut Option<AXElement>,
) -> Result<OpenOutcome, AdapterError> {
    let menu_bar_item = parent_index == 0;
    wait_for_open(
        OpenTarget {
            menu_bar_item,
            parent_index,
        },
        deadline,
        || submenu_of(item, until(deadline)),
        |menu| read_open_state(item, menu, menu_bar_item, deadline),
        || press_level(item, menu_bar_item, deadline, opened),
    )
}

fn read_open_state(
    item: &AXElement,
    menu: Option<&AXElement>,
    menu_bar_item: bool,
    deadline: Deadline,
) -> Result<MenuOpenState, AdapterError> {
    let end = until(deadline);
    let selected = if menu_bar_item {
        surface_read::boolean(item, "AXSelected", end)?
    } else {
        None
    };
    let visible = match menu {
        Some(menu) => surface_read::boolean(menu, "AXVisible", end)?,
        None => None,
    };
    let hidden = match menu {
        Some(menu) => surface_read::boolean(menu, "AXHidden", end)?,
        None => None,
    };
    let positive_bounds = match menu {
        Some(menu) => crate::tree::element_bounds::read_bounds_with_deadline(menu, end)?
            .map(|bounds| bounds.width > 0.0 && bounds.height > 0.0),
        None => None,
    };
    Ok(menu_open_state::evidence(
        menu_bar_item,
        selected,
        visible,
        hidden,
        positive_bounds,
    ))
}

fn press_level(
    item: &AXElement,
    menu_bar_item: bool,
    deadline: Deadline,
    opened: &mut Option<AXElement>,
) -> Result<bool, AdapterError> {
    if !try_ax_action_or_err(item, "AXPress", deadline)? {
        return Ok(false);
    }
    if menu_bar_item {
        *opened = Some(item.clone());
    }
    Ok(true)
}

fn reread_after_open(
    item: &AXElement,
    segment: &str,
    deadline: Deadline,
) -> Result<SegmentLevel<AXElement>, AdapterError> {
    let started = Instant::now();
    loop {
        let level = read_level(item, deadline)?;
        let waited = started.elapsed();
        if !super::menu_segment_walk::needs_hydration(&level.titles, segment)
            || waited >= OPEN_WAIT
            || deadline.remaining() <= OPEN_POLL
        {
            return Ok(level);
        }
        std::thread::sleep(OPEN_POLL);
    }
}

/// Closes a menu the walk opened, on a budget of its own: the request's deadline may already be spent by the
/// time a refusal needs the menu closed.
pub(crate) fn close(opened: Option<&AXElement>) {
    let Some(top) = opened else {
        return;
    };
    let Ok(deadline) = close_deadline() else {
        return;
    };
    let cancelled = submenu_of(top, until(deadline))
        .ok()
        .flatten()
        .is_some_and(|menu| try_ax_action_or_err(&menu, "AXCancel", deadline).unwrap_or(false));
    if !cancelled {
        let _ = try_ax_action_or_err(top, "AXCancel", deadline);
    }
}

fn until(deadline: Deadline) -> Instant {
    Instant::now() + deadline.remaining()
}
