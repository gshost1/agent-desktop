use super::{legacy_engine::refusal, window_binding::WindowBinding};
use crate::engine::{identity::node_table::NodeTable, node_key::NodeKey};
use crate::{
    AppInfo, Deadline, EngineError, NodeId, PlatformAdapter, ProcessIdentity, RefusalCode,
    WindowFilter, WindowInfo, WindowKind, WindowSummary,
};
use std::collections::HashMap;
use std::time::Duration;

pub(super) fn list(
    adapter: &dyn PlatformAdapter,
    app: &AppInfo,
    deadline: Deadline,
) -> Result<Vec<WindowInfo>, EngineError> {
    deadline.ensure_remaining()?;
    let filter = WindowFilter {
        focused_only: false,
        app: Some(app.name.clone()),
    };
    let mut windows = adapter.list_windows(&filter, deadline)?;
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

pub(super) fn bind(
    adapter: &dyn PlatformAdapter,
    table: &mut NodeTable,
    app: &AppInfo,
    windows: &[WindowInfo],
    deadline: Deadline,
) -> Result<(Vec<WindowSummary>, Vec<WindowBinding>), EngineError> {
    let surfaces: HashMap<_, _> = app
        .process_instance
        .as_ref()
        .filter(|_| !windows.is_empty())
        .and_then(|instance| {
            let process = ProcessIdentity::new(app.pid, instance);
            adapter
                .list_surfaces(process, deadline.capped(Duration::from_millis(100)))
                .ok()
        })
        .into_iter()
        .flatten()
        .filter_map(|surface| {
            let kind = match surface.kind.as_str() {
                "sheet" => WindowKind::Sheet,
                "dialog" => WindowKind::Dialog,
                "alert" => WindowKind::Alert,
                _ => return None,
            };
            Some((surface.id, kind))
        })
        .collect();
    let pid = i32::try_from(app.pid).map_err(|_| {
        refusal(
            RefusalCode::Internal,
            "Process id exceeds the engine's range",
        )
    })?;
    let mut summaries = Vec::with_capacity(windows.len());
    let bindings = windows
        .iter()
        .map(|info| {
            let id = table.try_assign(&NodeKey::Path {
                pid,
                path: format!("window:{}", info.id),
            })?;
            summaries.push(WindowSummary {
                id,
                kind: surfaces
                    .get(&info.id)
                    .copied()
                    .unwrap_or(WindowKind::Window),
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
    Ok((summaries, bindings))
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
