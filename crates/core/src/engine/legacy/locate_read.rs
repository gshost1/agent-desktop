use super::{
    app_state::LegacyAppState, degraded_inventory, live_app::LiveApp, locate, read_window,
    read_window::ReadResult, read_window_refresh, window_read::WindowRead,
};
use crate::locator::live_locator::DeferredRowScan;
use crate::{
    AdapterError, AppModel, Deadline, EngineError, EngineLocator, PlatformAdapter, RefusalCode,
};
use std::time::{SystemTime, UNIX_EPOCH};

const STARTUP_MS: u128 = 2_000;

pub(super) fn refresh(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    locator: &EngineLocator,
    deadline: Deadline,
) -> Result<ReadResult, EngineError> {
    let read = read_window_refresh::refresh_locator(adapter, app, state, locator, deadline)?;
    let read = if deadline.remaining() >= std::time::Duration::from_millis(250)
        && may_be_incomplete(&read.model)
        && locate::candidates(&read.model, &state.descriptions, locator)
            .is_err_and(|error| error.code == RefusalCode::LocateNotFound)
    {
        read_window_refresh::refresh_locator(adapter, app, state, locator, deadline)?
    } else {
        read
    };
    ensure_exhaustive(&read.model, state.locator_scan_complete)?;
    Ok(read)
}

pub(super) fn ensure_exhaustive(model: &AppModel, scan_complete: bool) -> Result<(), EngineError> {
    if model.truncated.is_none() || (scan_complete && !degraded_inventory::cg_truncated(model)) {
        return Ok(());
    }
    Err(incomplete_evidence(model))
}

pub(super) fn incomplete_evidence(model: &AppModel) -> EngineError {
    if degraded_inventory::cg_truncated(model) {
        return degraded_inventory::incomplete_query();
    }
    AdapterError::timeout("The window read ended before locator evidence was complete")
        .with_details(serde_json::json!({
            "kind": "locator_incomplete",
            "retryable": true,
        }))
        .into()
}

pub(super) fn refresh_action(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    locator: &EngineLocator,
    deadline: Deadline,
) -> Result<ReadResult, EngineError> {
    let read = refresh_action_once(adapter, app, state, locator, deadline)?;
    if deadline.remaining() >= std::time::Duration::from_millis(250)
        && may_be_incomplete(&read.model)
        && locate::candidates(&read.model, &state.descriptions, locator)
            .is_err_and(|error| error.code == RefusalCode::LocateNotFound)
    {
        return refresh_action_once(adapter, app, state, locator, deadline);
    }
    Ok(read)
}

fn refresh_action_once(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    locator: &EngineLocator,
    deadline: Deadline,
) -> Result<ReadResult, EngineError> {
    if state.observation_busy {
        if let EngineLocator::Match { within, after, .. } = locator
            && let Some(crate::Anchor::Id { id }) = within.as_ref().or(after.as_ref())
            && let Some(window) = state.window_for_node(*id)
        {
            return read_window_refresh::refresh_action_or_default_scanned(
                adapter,
                app,
                state,
                Some(window),
                deadline,
                DeferredRowScan::for_locator(locator),
            );
        }
        return read_window::read(adapter, app, state, WindowRead::OnScreenForAction, deadline);
    }
    let window = state
        .history
        .latest()
        .and_then(|model| locate::locator_window_hint(model, &state.descriptions, locator));
    read_window_refresh::refresh_action_or_default_scanned(
        adapter,
        app,
        state,
        window,
        deadline,
        DeferredRowScan::for_locator(locator),
    )
}

fn may_be_incomplete(model: &AppModel) -> bool {
    let recently_started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|now| {
            now.as_millis()
                .checked_sub(u128::from(model.app.started_ms))
        })
        .is_some_and(|age| age <= STARTUP_MS);
    recently_started
        || model
            .windows
            .iter()
            .all(|window| window.body.items.is_empty())
}

#[cfg(test)]
#[path = "locate_read_tests.rs"]
mod tests;
