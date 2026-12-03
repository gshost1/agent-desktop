use super::menu_close_deadline::close_deadline;
use super::menu_level::{MenuLevel, submenu_of};
use super::menu_open_outcome::OpenOutcome;
use super::menu_open_state::{self, MenuOpenState};
use super::menu_open_wait::{OPEN_POLL, OPEN_WAIT, OpenTarget, wait_for_open};
use super::menu_path_errors as errors;
use super::menu_segment_walk::{SegmentLevel, walk_segments};
use crate::actions::ax_helpers::try_ax_action_or_err;
use crate::tree::{AXElement, properties::element::element_for_pid, surface_read};
use agent_desktop_core::actions::{menu_pick::MenuPick, menu_title_match::pick_menu_item};
use agent_desktop_core::{AdapterError, Deadline, DeliverySemantics};
use std::time::Instant;

/// The item a menu path ends at, and the menu-bar item the walk had to open to read lazily built items.
pub(crate) struct ResolvedMenuPath {
    pub(crate) target: AXElement,
    pub(crate) opened: Option<AXElement>,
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
        .map(|target| ResolvedMenuPath { target, opened })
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
) -> Result<AXElement, AdapterError> {
    let Some(first) = segments.first() else {
        return Err(errors::empty_path());
    };
    let app = element_for_pid(pid);
    let Some(menubar) = surface_read::element(&app, "AXMenuBar", until(deadline))? else {
        return Err(errors::segment_missing(0, first, &[]));
    };
    let bar = MenuLevel::read(&menubar, "AXMenuBarItem", until(deadline))?;
    let top = pick(&bar, 0, first)?;
    let root = top.clone();
    walk_segments(
        top,
        segments,
        |item, parent_index| open_level(&root, item, parent_index, deadline, opened),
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
    root: &AXElement,
    item: &AXElement,
    parent_index: usize,
    deadline: Deadline,
    opened: &mut Option<AXElement>,
) -> Result<OpenOutcome, AdapterError> {
    let menu_bar_item = crate::tree::same_element(root, item);
    wait_for_open(
        OpenTarget {
            menu_bar_item,
            parent_index,
        },
        deadline,
        || submenu_of(item, until(deadline)),
        |menu| read_open_state(item, menu, menu_bar_item, deadline),
        || press_level(root, item, menu_bar_item, deadline, opened),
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
    root: &AXElement,
    item: &AXElement,
    menu_bar_item: bool,
    deadline: Deadline,
    opened: &mut Option<AXElement>,
) -> Result<bool, AdapterError> {
    if !menu_bar_item {
        return try_ax_action_or_err(item, "AXPress", deadline);
    }
    if !try_ax_action_or_err(root, "AXPress", deadline)? {
        return Ok(false);
    }
    *opened = Some(root.clone());
    Ok(true)
}

fn pick(level: &MenuLevel, index: usize, segment: &str) -> Result<AXElement, AdapterError> {
    match pick_menu_item(&level.title_refs(), segment) {
        MenuPick::Found(found) => {
            if !level.enabled.get(found).copied().unwrap_or(true) {
                return Err(errors::segment_disabled(index, segment));
            }
            Ok(level.items[found].clone())
        }
        MenuPick::Missing => Err(errors::segment_missing(index, segment, &level.titles)),
        MenuPick::Ambiguous(hits) => Err(errors::segment_ambiguous(
            index,
            segment,
            hits.iter().map(|hit| level.titles[*hit].clone()).collect(),
        )),
    }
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
