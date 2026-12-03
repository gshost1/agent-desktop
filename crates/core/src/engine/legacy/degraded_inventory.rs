use super::{
    app_state::LegacyAppState, inventory_model::empty_window, live_app::LiveApp,
    read_window::ReadResult, window_binding::WindowBinding, window_inventory,
};
use crate::adapter::accessibility_window::AccessibilityWindow;
use crate::{
    AdapterError, AppModel, EngineError, NodeId, PlatformAdapter, Truncation,
    WINDOW_INVENTORY_TIMEOUT_KIND, WindowInfo, WindowKind, WindowSummary,
};

pub(super) const CG_STALL_REASON: &str = "core_graphics_window_inventory_stalled";

pub(super) fn incomplete_query() -> EngineError {
    AdapterError::timeout(
        "CoreGraphics window inventory stalled before the query could rule out a match",
    )
    .with_details(serde_json::json!({
        "kind": WINDOW_INVENTORY_TIMEOUT_KIND,
        "retryable": true,
    }))
    .into()
}

pub(super) fn cg_truncated(model: &AppModel) -> bool {
    model
        .truncated
        .as_ref()
        .is_some_and(|truncated| truncated.reason == CG_STALL_REASON)
}

pub(super) fn retain_known(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
) -> Result<ReadResult, EngineError> {
    let mut model = partial_model(app, state.history.latest());
    let windows = adapter.cached_windows(&app.info).unwrap_or_default();
    for info in windows
        .iter()
        .filter(|info| window_inventory::belongs_to(info, &app.info))
    {
        let Some(binding) = state
            .windows
            .iter()
            .find(|binding| binding.window_id == info.id)
        else {
            continue;
        };
        if !model.windows.iter().any(|window| window.id == binding.id) {
            model
                .windows
                .push(empty_window(&summarize(binding.id, info)));
        }
    }
    save_partial(state, model).map(|model| ReadResult {
        model,
        focused: None,
        committed: true,
        locator_scan_complete: false,
        locator_scan_ambiguous: false,
    })
}

pub(super) fn bind_after_action(
    app: &LiveApp,
    state: &mut LegacyAppState,
    windows: Vec<AccessibilityWindow>,
) -> Result<AppModel, EngineError> {
    let mut model = partial_model(app, state.history.latest());
    for AccessibilityWindow { info, surface_kind } in windows.into_iter().filter(|window| {
        window_inventory::belongs_to(&window.info, &app.info) && !window.info.id.is_empty()
    }) {
        let id = window_inventory::assign_window(&mut state.table, app.id.pid, &info.id)?;
        if !model.windows.iter().any(|window| window.id == id) {
            let mut summary = summarize(id, &info);
            if let Some(kind) = surface_kind
                .as_deref()
                .and_then(window_inventory::kind_from_role)
            {
                summary.kind = kind;
            }
            model.windows.push(empty_window(&summary));
        }
        if !state.windows.iter().any(|binding| binding.id == id) {
            state.windows.push(WindowBinding {
                id,
                window_id: info.id,
            });
        }
    }
    save_partial(state, model)
}

fn save_partial(state: &mut LegacyAppState, mut model: AppModel) -> Result<AppModel, EngineError> {
    if state.history.latest() != Some(&model) {
        model.version = model
            .version
            .checked_add(1)
            .ok_or_else(|| AdapterError::internal("Legacy model version exhausted"))?;
    }
    state.history.push(model.clone());
    state.observation_busy = true;
    Ok(model)
}

fn partial_model(app: &LiveApp, previous: Option<&AppModel>) -> AppModel {
    let mut model = previous.cloned().unwrap_or_else(|| AppModel {
        app: app.id.clone(),
        version: 0,
        windows: Vec::new(),
        menubar: None,
        focused: None,
        truncated: None,
    });
    model.truncated = Some(Truncation {
        nodes_read: 0,
        reason: CG_STALL_REASON.into(),
    });
    model
}

fn summarize(id: NodeId, info: &WindowInfo) -> WindowSummary {
    WindowSummary {
        id,
        kind: WindowKind::Window,
        title: info.title.clone(),
        on_screen: info.state.minimized != Some(true) && info.state.visible.unwrap_or(true),
        focused: info.state.is_focused,
    }
}

#[cfg(test)]
#[path = "degraded_inventory_tests.rs"]
mod tests;
