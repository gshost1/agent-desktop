use super::{
    action_for, app_state::LegacyAppState, live_app::LiveApp, locate, locate_read,
    locator_description::LocatorDescription, model_walk, read_window::ReadResult,
    read_window_refresh,
};
use crate::locator::live_locator::DeferredRowScan;
use crate::refs::ref_identity::element_token;
use crate::{
    AppModel, Deadline, EngineAction, EngineError, NodeId, PlatformAdapter, RefusalCode, ScrollTo,
    Target,
};
use std::collections::BTreeMap;

pub(super) struct TargetRefresh<'a> {
    pub(super) target: &'a Target,
    pub(super) action: &'a EngineAction,
    pub(super) deadline: Deadline,
}

pub(super) fn resolve(
    adapter: &dyn PlatformAdapter,
    model: &AppModel,
    state: &LegacyAppState,
    target: &Target,
    action: &EngineAction,
) -> Result<NodeId, EngineError> {
    match target {
        Target::Id { id }
            if !matches!(action, EngineAction::Drag { .. })
                && tokened_missing_in_truncated(adapter, model, state, *id) =>
        {
            Ok(*id)
        }
        _ => locate::resolve(model, &state.descriptions, target),
    }
}

pub(super) fn window_of(model: &AppModel, state: &LegacyAppState, id: NodeId) -> Option<NodeId> {
    model_walk::window_of(model, id).or_else(|| state.window_for_node(id))
}

fn tokened_missing_in_truncated(
    adapter: &dyn PlatformAdapter,
    model: &AppModel,
    state: &LegacyAppState,
    id: NodeId,
) -> bool {
    adapter.retains_element_tokens()
        && model.truncated.is_some()
        && !model_walk::contains(model, id)
        && tokened_entry(state, id)
}

pub(super) fn refresh_target(
    adapter: &dyn PlatformAdapter,
    live: &LiveApp,
    state: &mut LegacyAppState,
    refresh: TargetRefresh<'_>,
) -> Result<ReadResult, EngineError> {
    match refresh.target {
        Target::Id { id } => {
            if !state.table.knows(*id) {
                return Err(locate::stale());
            }
            if can_skip_target_refresh(adapter, state, *id, refresh.action) {
                return state
                    .history
                    .latest()
                    .cloned()
                    .map(|model| ReadResult {
                        model,
                        focused: None,
                        committed: true,
                        locator_scan_complete: false,
                        locator_scan_ambiguous: false,
                    })
                    .ok_or_else(locate::stale);
            }
            let window = state.window_for_node(*id);
            let read = read_window_refresh::refresh_for_action_scanned(
                adapter,
                live,
                state,
                window,
                refresh.deadline,
                None,
            )
            .map_err(|error| {
                if error.code == RefusalCode::WindowNotFound {
                    locate::stale()
                } else {
                    error
                }
            })?;
            if let EngineAction::Drag { to } = refresh.action
                && matches!(to, Target::Locate { .. } | Target::Block { .. })
            {
                ensure_action_evidence(
                    &read.model,
                    &state.descriptions,
                    to,
                    read.locator_scan_complete,
                    read.locator_scan_ambiguous,
                )?;
            }
            Ok(read)
        }
        Target::Locate { locator } => {
            let read =
                locate_read::refresh_action(adapter, live, state, locator, refresh.deadline)?;
            ensure_action_evidence(
                &read.model,
                &state.descriptions,
                refresh.target,
                read.locator_scan_complete,
                read.locator_scan_ambiguous,
            )?;
            Ok(read)
        }
        Target::Block { .. } => {
            let window = state
                .history
                .latest()
                .and_then(|model| locate::window_hint(model, &state.descriptions, refresh.target));
            let read = read_window_refresh::refresh_action_or_default_scanned(
                adapter,
                live,
                state,
                window,
                refresh.deadline,
                DeferredRowScan::for_target(refresh.target),
            )?;
            ensure_action_evidence(
                &read.model,
                &state.descriptions,
                refresh.target,
                read.locator_scan_complete,
                read.locator_scan_ambiguous,
            )?;
            Ok(read)
        }
    }
}

fn ensure_action_evidence(
    model: &AppModel,
    descriptions: &BTreeMap<NodeId, LocatorDescription>,
    target: &Target,
    scan_complete: bool,
    scan_ambiguous: bool,
) -> Result<(), EngineError> {
    if model.truncated.is_none()
        || (scan_complete && !super::degraded_inventory::cg_truncated(model))
    {
        if scan_ambiguous && !super::degraded_inventory::cg_truncated(model) {
            if let Err(error) = locate::resolve(model, descriptions, target)
                && error.code == RefusalCode::LocateAmbiguous
            {
                return Err(error);
            }
            return Err(locate::ambiguous(Vec::new()));
        }
        return Ok(());
    }
    if let Err(error) = locate::resolve(model, descriptions, target)
        && error.code == RefusalCode::LocateAmbiguous
    {
        return Err(error);
    }
    Err(locate_read::incomplete_evidence(model))
}

fn can_skip_target_refresh(
    adapter: &dyn PlatformAdapter,
    state: &LegacyAppState,
    id: NodeId,
    action: &EngineAction,
) -> bool {
    if !adapter.retains_element_tokens() || state.observation_busy {
        return false;
    }
    let Some(model) = state.history.latest() else {
        return false;
    };
    if !model_walk::contains(model, id) && !tokened_missing_in_truncated(adapter, model, state, id)
    {
        return false;
    }
    if matches!(
        action,
        EngineAction::Press {
            in_target: true,
            ..
        }
    ) && state.window_id(id).is_some()
    {
        return true;
    }
    if !tokened_entry(state, id) {
        return false;
    }
    match action {
        EngineAction::Drag { .. } => false,
        EngineAction::Scroll {
            to: ScrollTo::Into { id: into },
        } => tokened_entry(state, *into) && model_walk::contains(model, *into),
        _ => true,
    }
}

fn tokened_entry(state: &LegacyAppState, id: NodeId) -> bool {
    state
        .entry(id)
        .is_some_and(|entry| element_token(entry).is_some())
}

pub(super) fn block_dispatch(
    model: &AppModel,
    state: &LegacyAppState,
    id: NodeId,
    action: &EngineAction,
) -> Result<NodeId, EngineError> {
    match action {
        EngineAction::Scroll {
            to: ScrollTo::Into { id: child },
        } => {
            if model_walk::inside(model, id, *child) {
                Ok(*child)
            } else {
                Err(action_for::unsupported(
                    "Scroll destination is outside the target block",
                ))
            }
        }
        EngineAction::Scroll { .. } if state.entry(id).is_some() => Ok(id),
        EngineAction::Scroll { .. } => {
            let mut first = None;
            model_walk::visit(model, |_, path, node| {
                if first.is_none() && path.contains(&id) && state.entry(node.id()).is_some() {
                    first = Some(node.id());
                }
            });
            first.ok_or_else(|| {
                action_for::unsupported("Scrollable block has no actionable descendant")
            })
        }
        _ => Err(action_for::unsupported(
            "Action requires an actionable element",
        )),
    }
}
