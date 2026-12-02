use super::{legacy_engine::refusal, read_retry, window_binding::WindowBinding};
use crate::adapter::accessibility_window::AccessibilityWindow;
use crate::engine::{identity::node_table::NodeTable, node_key::NodeKey};
use crate::{
    AppInfo, Deadline, EngineError, EngineTiming, NodeId, PlatformAdapter, ProcessIdentity,
    RefusalCode, WindowFilter, WindowInfo, WindowKind, WindowSummary,
};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

const INVENTORY_ATTEMPT: Duration = Duration::from_secs(1);

pub(super) struct WindowInventory {
    pub(super) accessibility_only: bool,
    pub(super) infos: Vec<WindowInfo>,
    pub(super) summaries: Vec<WindowSummary>,
    pub(super) bindings: Vec<WindowBinding>,
    pub(super) item_counts: HashMap<NodeId, u32>,
    pub(super) native_kinds: HashSet<NodeId>,
}

pub(super) fn list(
    adapter: &dyn PlatformAdapter,
    app: &AppInfo,
    deadline: Deadline,
) -> Result<Vec<WindowInfo>, EngineError> {
    list_with_retry_budget(adapter, app, deadline, |budget, _| budget)
}

pub(super) fn list_for_model(
    adapter: &dyn PlatformAdapter,
    app: &AppInfo,
    deadline: Deadline,
) -> Result<Vec<WindowInfo>, EngineError> {
    list_with_retry_budget(adapter, app, deadline, read_retry::stop_on_cg_stall)
}

fn list_with_retry_budget(
    adapter: &dyn PlatformAdapter,
    app: &AppInfo,
    deadline: Deadline,
    retry_budget: impl FnMut(Deadline, &crate::AdapterError) -> Deadline,
) -> Result<Vec<WindowInfo>, EngineError> {
    let filter = WindowFilter {
        focused_only: false,
        app: Some(app.name.clone()),
    };
    let mut cap = INVENTORY_ATTEMPT;
    let mut windows = read_retry::until_with_retry_budget(
        deadline,
        "inventory_retry",
        |budget| {
            let attempt = if budget.remaining() <= cap.saturating_add(read_retry::RETRY_INTERVAL) {
                budget
            } else {
                budget.capped(cap)
            };
            cap = cap.saturating_mul(2);
            let _timing = EngineTiming::start("inventory", attempt);
            adapter.list_windows(&filter, attempt)
        },
        retry_budget,
    )?;
    windows.retain(|info| belongs_to(info, app) && !info.id.is_empty());
    Ok(windows)
}

pub(super) fn belongs_to(info: &WindowInfo, app: &AppInfo) -> bool {
    info.pid == app.pid
        && app
            .process_instance
            .as_ref()
            .is_none_or(|instance| info.process_instance.as_ref() == Some(instance))
}

pub(super) fn valid_accessibility_windows(windows: &[AccessibilityWindow], app: &AppInfo) -> bool {
    let mut ids = HashSet::new();
    app.process_instance.is_some()
        && windows.iter().all(|window| {
            let info = &window.info;
            belongs_to(info, app) && !info.id.is_empty() && ids.insert(&info.id)
        })
}

pub(super) fn bind(
    adapter: &dyn PlatformAdapter,
    table: &mut NodeTable,
    app: &AppInfo,
    windows: Vec<WindowInfo>,
    deadline: Deadline,
) -> Result<WindowInventory, EngineError> {
    let surfaces: HashMap<_, _> = app
        .process_instance
        .as_ref()
        .filter(|_| !windows.is_empty())
        .and_then(|instance| {
            let process = ProcessIdentity::new(app.pid, instance);
            adapter
                .list_engine_window_surfaces(process, deadline.capped(Duration::from_millis(100)))
                .ok()
        })
        .into_iter()
        .flatten()
        .filter_map(|surface| {
            let kind = kind_from_role(&surface.kind)?;
            Some((surface.id, (kind, surface.item_count)))
        })
        .collect();
    bind_windows(app, table, windows, surfaces, false)
}

pub(super) fn kind_from_role(role: &str) -> Option<WindowKind> {
    Some(match role {
        "window" => WindowKind::Window,
        "sheet" => WindowKind::Sheet,
        "dialog" => WindowKind::Dialog,
        "alert" => WindowKind::Alert,
        "popover" => WindowKind::Popover,
        _ => return None,
    })
}

pub(super) fn bind_accessibility(
    table: &mut NodeTable,
    app: &AppInfo,
    windows: Vec<AccessibilityWindow>,
) -> Result<WindowInventory, EngineError> {
    let surfaces = windows
        .iter()
        .filter_map(|window| {
            let kind = kind_from_role(window.surface_kind.as_deref()?)?;
            Some((window.info.id.clone(), (kind, None)))
        })
        .collect();
    let infos = windows.into_iter().map(|window| window.info).collect();
    bind_windows(app, table, infos, surfaces, true)
}

fn bind_windows(
    app: &AppInfo,
    table: &mut NodeTable,
    windows: Vec<WindowInfo>,
    surfaces: HashMap<String, (WindowKind, Option<usize>)>,
    accessibility_only: bool,
) -> Result<WindowInventory, EngineError> {
    let pid = i32::try_from(app.pid).map_err(|_| {
        refusal(
            RefusalCode::Internal,
            "Process id exceeds the engine's range",
        )
    })?;
    let mut summaries = Vec::with_capacity(windows.len());
    let mut item_counts = HashMap::new();
    let mut native_kinds = HashSet::new();
    let bindings = windows
        .iter()
        .map(|info| {
            let id = assign_window(table, pid, &info.id)?;
            let surface = surfaces.get(&info.id).copied();
            if accessibility_only && surface.is_some() {
                native_kinds.insert(id);
            }
            let (kind, count) = surface.unwrap_or((WindowKind::Window, None));
            if let Some(count) = count {
                item_counts.insert(id, u32::try_from(count).unwrap_or(u32::MAX));
            }
            summaries.push(WindowSummary {
                id,
                kind,
                title: info.title.clone(),
                on_screen: info.state.minimized != Some(true) && info.state.visible.unwrap_or(true),
                focused: info.state.is_focused,
            });
            Ok::<_, EngineError>(WindowBinding {
                id,
                window_id: info.id.clone(),
            })
        })
        .collect::<Result<_, _>>()?;
    Ok(WindowInventory {
        accessibility_only,
        infos: windows,
        summaries,
        bindings,
        item_counts,
        native_kinds,
    })
}

pub(super) fn assign_window(
    table: &mut NodeTable,
    pid: i32,
    window_id: &str,
) -> Result<NodeId, EngineError> {
    Ok(table.try_assign(&NodeKey::Path {
        pid,
        path: format!("window:{window_id}"),
    })?)
}

pub(super) fn select(
    summaries: &[WindowSummary],
    window: Option<NodeId>,
) -> Result<Option<&WindowSummary>, EngineError> {
    match window {
        Some(id) => summaries
            .iter()
            .find(|summary| summary.id == id)
            .map(Some)
            .ok_or_else(missing_window),
        None => Ok(summaries
            .iter()
            .find(|summary| summary.focused)
            .or_else(|| summaries.first())),
    }
}

pub(super) fn missing_window() -> EngineError {
    refusal(RefusalCode::WindowNotFound, "Window is no longer available")
}

#[cfg(test)]
#[path = "window_inventory_tests.rs"]
mod tests;
