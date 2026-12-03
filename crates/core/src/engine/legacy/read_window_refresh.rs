use super::{
    app_state::LegacyAppState, live_app::LiveApp, locate, read_window, window_read::WindowRead,
};
use crate::locator::live_locator::DeferredRowScan;
use crate::{
    Anchor, AppModel, Deadline, EngineError, EngineLocator, NodeId, PlatformAdapter, RefusalCode,
};
use std::sync::Arc;

pub(super) fn refresh_locator(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    locator: &EngineLocator,
    deadline: Deadline,
) -> Result<AppModel, EngineError> {
    locate::ensure_supported(locator)?;
    if state.observation_busy {
        if let EngineLocator::Match { within, after, .. } = locator
            && let Some(Anchor::Id { id }) = within.as_ref().or(after.as_ref())
            && let Some(window) = state.window_for_node(*id)
        {
            return refresh_or_default_scanned(adapter, app, state, Some(window), deadline, None);
        }
        return read_window::read(adapter, app, state, WindowRead::OnScreen, deadline)
            .map(|(model, _)| model);
    }
    let window = state
        .history
        .latest()
        .and_then(|model| locate::locator_window_hint(model, &state.descriptions, locator));
    let scan = DeferredRowScan::for_locator(locator);
    refresh_or_default_scanned(adapter, app, state, window, deadline, scan)
}

pub(super) fn refresh_or_default(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    window: Option<NodeId>,
    deadline: Deadline,
) -> Result<AppModel, EngineError> {
    refresh_or_default_scanned(adapter, app, state, window, deadline, None)
}

fn refresh_or_default_scanned(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    window: Option<NodeId>,
    deadline: Deadline,
    scan: Option<Arc<DeferredRowScan>>,
) -> Result<AppModel, EngineError> {
    match refresh_scanned(adapter, app, state, window, deadline, scan.clone()) {
        Err(error) if window.is_some() && error.code == RefusalCode::WindowNotFound => {
            refresh_scanned(adapter, app, state, None, deadline, scan)
        }
        result => result,
    }
}

pub(super) fn refresh(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    window: Option<NodeId>,
    deadline: Deadline,
) -> Result<AppModel, EngineError> {
    refresh_scanned(adapter, app, state, window, deadline, None)
}

fn refresh_scanned(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    window: Option<NodeId>,
    deadline: Deadline,
    scan: Option<Arc<DeferredRowScan>>,
) -> Result<AppModel, EngineError> {
    let selection = if scan.is_some() {
        WindowRead::ForLocate { window, scan }
    } else {
        WindowRead::One(window)
    };
    read_window::read(adapter, app, state, selection, deadline).map(|(model, _)| model)
}

pub(super) fn refresh_for_action(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    window: Option<NodeId>,
    deadline: Deadline,
) -> Result<AppModel, EngineError> {
    refresh_for_action_scanned(adapter, app, state, window, deadline, None)
}

pub(super) fn refresh_for_action_scanned(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    window: Option<NodeId>,
    deadline: Deadline,
    scan: Option<Arc<DeferredRowScan>>,
) -> Result<AppModel, EngineError> {
    read_window::read(
        adapter,
        app,
        state,
        WindowRead::ForAction {
            window,
            needs_menubar: false,
            scan,
        },
        deadline,
    )
    .map(|(model, _)| model)
}

pub(super) fn refresh_action_or_default_scanned(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    window: Option<NodeId>,
    deadline: Deadline,
    scan: Option<Arc<DeferredRowScan>>,
) -> Result<AppModel, EngineError> {
    match refresh_for_action_scanned(adapter, app, state, window, deadline, scan.clone()) {
        Err(error) if window.is_some() && error.code == RefusalCode::WindowNotFound => {
            refresh_for_action_scanned(adapter, app, state, None, deadline, scan)
        }
        result => result,
    }
}

pub(super) fn refresh_with_focus(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    window: Option<NodeId>,
    deadline: Deadline,
) -> Result<(AppModel, Option<NodeId>), EngineError> {
    read_window::read(
        adapter,
        app,
        state,
        WindowRead::ForAction {
            window,
            needs_menubar: true,
            scan: None,
        },
        deadline,
    )
}

pub(super) fn refresh_on_screen(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    deadline: Deadline,
) -> Result<AppModel, EngineError> {
    read_window::read(adapter, app, state, WindowRead::OnScreen, deadline).map(|(model, _)| model)
}
