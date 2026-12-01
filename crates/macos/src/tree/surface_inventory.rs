use crate::system::process::process_identity::ProcessIdentity;
use crate::system::window::popup_menu_window::{menu_window_numbers, searched_past_budget};
use crate::tree::surface_window_ids::{SurfaceRead, WindowSurfaces, surfaces_from_windows};
use crate::tree::{AXElement, properties::element::element_for_pid};
use agent_desktop_core::{AdapterError, ErrorCode, SurfaceInfo};
use std::time::Instant;

pub(crate) fn list_surfaces_for_process(
    identity: ProcessIdentity,
    deadline: Instant,
) -> Result<Vec<SurfaceInfo>, AdapterError> {
    list_surfaces_with_window_evidence(identity, deadline, |_| None)
}

pub(crate) fn list_engine_window_surfaces(
    identity: ProcessIdentity,
    deadline: Instant,
) -> Result<Vec<SurfaceInfo>, AdapterError> {
    super::app_menu::observe(identity, deadline, || {
        window_surfaces_with(identity.pid(), deadline, engine_window_kind)
    })
}

pub(crate) fn list_raised_surfaces_for_process(
    identity: ProcessIdentity,
    deadline: Instant,
) -> Result<Vec<SurfaceInfo>, AdapterError> {
    list_surfaces_with_window_evidence(identity, deadline, |pid| {
        menu_window_numbers(pid, deadline)
            .ok()
            .map(|windows| !windows.is_empty())
    })
}

fn list_surfaces_with_window_evidence(
    identity: ProcessIdentity,
    deadline: Instant,
    menu_window_present: impl Fn(i32) -> Option<bool>,
) -> Result<Vec<SurfaceInfo>, AdapterError> {
    let pid = identity.pid();
    let windows = super::app_menu::observe(identity, deadline, || window_surfaces(pid, deadline))?;
    let menus = super::app_menu::observe(identity, deadline, || {
        let menus = super::app_menu::open_menus_with_window_evidence(pid, deadline, || {
            menu_window_present(pid)
        })?;
        read_menu_surfaces(menus, deadline)
    });
    finish_surface_inventory(windows, menus, || menu_window_numbers(pid, deadline))
}

fn finish_surface_inventory(
    windows: Vec<SurfaceInfo>,
    menus: Result<Vec<SurfaceInfo>, AdapterError>,
    menu_windows: impl FnOnce() -> Result<Vec<i64>, AdapterError>,
) -> Result<Vec<SurfaceInfo>, AdapterError> {
    combine_surfaces(windows, settle_by_window_server(menus, menu_windows))
}

/// Reads every window the application publishes, plus its focused window,
/// which is where a sheet that is not listed among the windows shows up.
fn window_surfaces(pid: i32, deadline: Instant) -> Result<Vec<SurfaceInfo>, AdapterError> {
    window_surfaces_with(pid, deadline, legacy_surface_kind)
}

type ClassifySurface = fn(Option<&str>, Option<&str>) -> Option<&'static str>;

fn window_surfaces_with(
    pid: i32,
    deadline: Instant,
    classify: ClassifySurface,
) -> Result<Vec<SurfaceInfo>, AdapterError> {
    let app = element_for_pid(pid);
    let mut windows = read_array(&app, "AXWindows", deadline)?.unwrap_or_default();
    if let Some(focused) = read_element(&app, "AXFocusedWindow", deadline)? {
        crate::tree::element_dedupe::push_unique(&mut windows, focused);
    }
    let mut reads = Vec::with_capacity(windows.len());
    for window in &windows {
        reads.push(read_window(window, deadline, classify)?);
    }
    Ok(surfaces_from_windows(reads))
}

fn read_window(
    window: &AXElement,
    deadline: Instant,
    classify: ClassifySurface,
) -> Result<WindowSurfaces, AdapterError> {
    let own = read_surface(window, deadline, classify)?;
    let mut children = Vec::new();
    for child in read_array(window, "AXChildren", deadline)?.unwrap_or_default() {
        if let Some(surface) = read_surface(&child, deadline, classify)? {
            children.push(surface);
        }
    }
    let number = if own.is_some() || !children.is_empty() {
        window_number(window, deadline)?
    } else {
        None
    };
    Ok(WindowSurfaces {
        number,
        own,
        children,
    })
}

fn read_surface(
    element: &AXElement,
    deadline: Instant,
    classify: ClassifySurface,
) -> Result<Option<SurfaceRead>, AdapterError> {
    let Some(kind) = surface_kind(element, deadline, classify)? else {
        return Ok(None);
    };
    Ok(Some(SurfaceRead {
        number: window_number(element, deadline)?,
        kind,
        title: read_title(element, deadline)?,
    }))
}

fn window_number(element: &AXElement, deadline: Instant) -> Result<Option<i64>, AdapterError> {
    match crate::system::window::window_bridge::window_id(element, deadline) {
        Err(error) if crate::system::window::window_bridge::is_unavailable(&error) => Ok(None),
        read => read,
    }
}

fn read_menu_surfaces(
    menus: Vec<(&'static str, String, AXElement)>,
    deadline: Instant,
) -> Result<Vec<SurfaceInfo>, AdapterError> {
    let mut surfaces = Vec::new();
    for (kind, id, menu) in menus {
        push_menu_surface(&menu, kind, id, deadline, &mut surfaces)?;
    }
    Ok(surfaces)
}

/// A menu search that stopped at its node cap is unfinished on every attempt
/// in a dense application. The window server lists every on-screen pop-up menu
/// window of the process. If none remain after the direct and focused AX
/// reads found no menu, settle the inventory without a menu entry.
fn settle_by_window_server(
    menus: Result<Vec<SurfaceInfo>, AdapterError>,
    menu_windows: impl FnOnce() -> Result<Vec<i64>, AdapterError>,
) -> Result<Vec<SurfaceInfo>, AdapterError> {
    match menus {
        Err(error) if searched_past_budget(&error) => match menu_windows() {
            Ok(windows) if windows.is_empty() => Ok(Vec::new()),
            _ => Err(error),
        },
        menus => menus,
    }
}

/// Proving that no context menu is open takes a walk of the whole application
/// tree, which a large application does not finish inside a short budget. The
/// sheets, popovers and alerts of the windows were already read, so an unfinished
/// menu scan keeps them and marks the menu kind unread on the application's
/// menu bar, the owner of every macOS menu. A missing `menu` entry is then
/// never mistaken for an observed absence.
fn combine_surfaces(
    windows: Vec<SurfaceInfo>,
    menus: Result<Vec<SurfaceInfo>, AdapterError>,
) -> Result<Vec<SurfaceInfo>, AdapterError> {
    match menus {
        Ok(mut surfaces) => {
            surfaces.extend(windows);
            Ok(surfaces)
        }
        Err(error) if menu_scan_unfinished(&error) => {
            let mut surfaces = windows;
            surfaces.push(SurfaceInfo {
                id: UNREAD_MENU_OWNER_ID.into(),
                kind: "menubar".into(),
                title: None,
                item_count: None,
                unclassified: vec!["menu".into()],
            });
            Ok(surfaces)
        }
        Err(error) => Err(error),
    }
}

const UNREAD_MENU_OWNER_ID: &str = "app/menubar";

fn menu_scan_unfinished(error: &AdapterError) -> bool {
    matches!(error.code, ErrorCode::AppUnresponsive | ErrorCode::Timeout)
}

fn push_menu_surface(
    menu: &AXElement,
    kind: &str,
    id: String,
    deadline: Instant,
    surfaces: &mut Vec<SurfaceInfo>,
) -> Result<(), AdapterError> {
    let title = read_title(menu, deadline)?;
    let item_count = read_array(menu, "AXChildren", deadline)?.map(|items| items.len());
    surfaces.push(SurfaceInfo {
        id,
        kind: kind.into(),
        title,
        item_count,
        unclassified: Vec::new(),
    });
    Ok(())
}

fn surface_kind(
    element: &AXElement,
    deadline: Instant,
    classify: ClassifySurface,
) -> Result<Option<&'static str>, AdapterError> {
    let role = read_string(element, "AXRole", deadline)?;
    let subrole = read_string(element, "AXSubrole", deadline)?;
    Ok(classify(role.as_deref(), subrole.as_deref()))
}

fn legacy_surface_kind(role: Option<&str>, subrole: Option<&str>) -> Option<&'static str> {
    match subrole {
        Some("AXSheet") => Some("sheet"),
        Some("AXPopover") => Some("popover"),
        Some("AXDialog" | "AXAlert") => Some("alert"),
        _ => match role {
            Some("AXSheet") => Some("sheet"),
            Some("AXPopover") => Some("popover"),
            _ => None,
        },
    }
}

pub(crate) fn engine_window_kind(
    role: Option<&str>,
    subrole: Option<&str>,
) -> Option<&'static str> {
    if subrole == Some("AXSystemDialog") {
        return Some("dialog");
    }
    legacy_surface_kind(role, subrole).or(match role {
        Some("AXDialog") => Some("dialog"),
        Some("AXAlert") => Some("alert"),
        _ => None,
    })
}

fn read_title(element: &AXElement, deadline: Instant) -> Result<Option<String>, AdapterError> {
    match read_string(element, "AXTitle", deadline)? {
        Some(title) => Ok(Some(title)),
        None => read_string(element, "AXDescription", deadline),
    }
}

fn read_string(
    element: &AXElement,
    attribute: &str,
    deadline: Instant,
) -> Result<Option<String>, AdapterError> {
    crate::tree::surface_read::string(element, attribute, deadline)
}

fn read_array(
    element: &AXElement,
    attribute: &str,
    deadline: Instant,
) -> Result<Option<Vec<AXElement>>, AdapterError> {
    crate::tree::surface_read::elements(element, attribute, deadline).map(Some)
}

fn read_element(
    element: &AXElement,
    attribute: &str,
    deadline: Instant,
) -> Result<Option<AXElement>, AdapterError> {
    crate::tree::surface_read::element(element, attribute, deadline)
}

#[cfg(test)]
#[path = "surface_inventory_tests.rs"]
mod tests;
