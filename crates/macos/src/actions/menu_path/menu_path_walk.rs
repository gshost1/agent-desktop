use super::menu_level::{MenuLevel, is_enabled, submenu_of};
use super::menu_path_errors as errors;
use crate::actions::ax_helpers::try_ax_action_or_err;
use crate::tree::{AXElement, properties::element::element_for_pid, surface_read};
use agent_desktop_core::actions::{menu_pick::MenuPick, menu_title_match::pick_menu_item};
use agent_desktop_core::{AdapterError, Deadline, DeliverySemantics};
use std::time::{Duration, Instant};

const OPEN_POLL: Duration = Duration::from_millis(25);
const OPEN_WAIT: Duration = Duration::from_millis(500);
const CLOSE_BUDGET_MS: u64 = 250;

/// The item a menu path ends at, and the menu-bar item the walk had to open to read lazily built items.
pub(crate) struct ResolvedMenuPath {
    pub(crate) target: AXElement,
    pub(crate) opened: Option<AXElement>,
}

/// Resolves every segment before anything is pressed. On a refusal, a menu the walk opened is closed again.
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
        .map_err(refused_before_press)
}

/// A read that failed while resolving sent nothing; only opening a lazily built menu touches the app, and that
/// press carries its own disposition.
fn refused_before_press(error: AdapterError) -> AdapterError {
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
    let mut item = pick(&bar, 0, first, deadline)?;
    let top = item.clone();
    for (index, segment) in segments.iter().enumerate().skip(1) {
        let previous = &segments[index - 1];
        let level = match submenu_of(&item, until(deadline))? {
            Some(menu) => MenuLevel::read(&menu, "AXMenuItem", until(deadline))?,
            None if opened.is_some() => return Err(errors::not_a_submenu(index - 1, previous)),
            None => MenuLevel {
                items: Vec::new(),
                titles: Vec::new(),
            },
        };
        let level = if needs_open(&level, segment) && opened.is_none() {
            open(&top, deadline, opened)?;
            reread_after_open(&item, segment, deadline)?
        } else {
            level
        };
        if level.is_empty() {
            return Err(errors::not_a_submenu(index - 1, previous));
        }
        item = pick(&level, index, segment, deadline)?;
    }
    Ok(item)
}

fn pick(
    level: &MenuLevel,
    index: usize,
    segment: &str,
    deadline: Deadline,
) -> Result<AXElement, AdapterError> {
    match pick_menu_item(&level.title_refs(), segment) {
        MenuPick::Found(found) => {
            let item = level.items[found].clone();
            if !is_enabled(&item, until(deadline))? {
                return Err(errors::segment_disabled(index, segment));
            }
            Ok(item)
        }
        MenuPick::Missing => Err(errors::segment_missing(index, segment, &level.titles)),
        MenuPick::Ambiguous(hits) => Err(errors::segment_ambiguous(
            index,
            segment,
            hits.iter().map(|hit| level.titles[*hit].clone()).collect(),
        )),
    }
}

fn needs_open(level: &MenuLevel, segment: &str) -> bool {
    level.is_empty() || pick_menu_item(&level.title_refs(), segment) == MenuPick::Missing
}

fn open(
    top: &AXElement,
    deadline: Deadline,
    opened: &mut Option<AXElement>,
) -> Result<(), AdapterError> {
    *opened = Some(top.clone());
    try_ax_action_or_err(top, "AXPress", deadline)?;
    Ok(())
}

fn reread_after_open(
    item: &AXElement,
    segment: &str,
    deadline: Deadline,
) -> Result<MenuLevel, AdapterError> {
    let started = Instant::now();
    loop {
        let level = match submenu_of(item, until(deadline))? {
            Some(menu) => MenuLevel::read(&menu, "AXMenuItem", until(deadline))?,
            None => MenuLevel {
                items: Vec::new(),
                titles: Vec::new(),
            },
        };
        let waited = started.elapsed();
        if !needs_open(&level, segment) || waited >= OPEN_WAIT || deadline.remaining() <= OPEN_POLL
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
    let Ok(deadline) = Deadline::after(CLOSE_BUDGET_MS) else {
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
