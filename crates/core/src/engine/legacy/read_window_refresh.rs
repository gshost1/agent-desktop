use super::{
    app_state::LegacyAppState, live_app::LiveApp, locate, read_window, window_read::WindowRead,
};
use crate::{
    Anchor, AppModel, Deadline, EngineError, EngineLocator, NodeId, PlatformAdapter, RefusalCode,
};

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
            return refresh_or_default(adapter, app, state, Some(window), deadline);
        }
        return read_window::read(adapter, app, state, WindowRead::OnScreen, deadline)
            .map(|(model, _)| model);
    }
    let window = state
        .history
        .latest()
        .and_then(|model| locate::locator_window_hint(model, &state.descriptions, locator));
    refresh_or_default(adapter, app, state, window, deadline)
}

pub(super) fn refresh_or_default(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    window: Option<NodeId>,
    deadline: Deadline,
) -> Result<AppModel, EngineError> {
    match refresh(adapter, app, state, window, deadline) {
        Err(error) if window.is_some() && error.code == RefusalCode::WindowNotFound => {
            refresh(adapter, app, state, None, deadline)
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
    read_window::read(adapter, app, state, WindowRead::One(window), deadline)
        .map(|(model, _)| model)
}

pub(super) fn refresh_for_action(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    window: Option<NodeId>,
    deadline: Deadline,
) -> Result<AppModel, EngineError> {
    read_window::read(
        adapter,
        app,
        state,
        WindowRead::ForAction {
            window,
            needs_menubar: false,
        },
        deadline,
    )
    .map(|(model, _)| model)
}

pub(super) fn refresh_action_or_default(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    window: Option<NodeId>,
    deadline: Deadline,
) -> Result<AppModel, EngineError> {
    match refresh_for_action(adapter, app, state, window, deadline) {
        Err(error) if window.is_some() && error.code == RefusalCode::WindowNotFound => {
            refresh_for_action(adapter, app, state, None, deadline)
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
