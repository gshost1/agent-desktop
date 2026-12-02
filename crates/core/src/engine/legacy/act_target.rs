use super::{
    action_for, app_state::LegacyAppState, live_app::LiveApp, locate, locate_read, model_walk,
    read_window,
};
use crate::refs::ref_identity::element_token;
use crate::{
    AppModel, Deadline, EngineAction, EngineError, NodeId, PlatformAdapter, RefusalCode, ScrollTo,
    Target,
};

pub(super) struct TargetRefresh<'a> {
    pub(super) target: &'a Target,
    pub(super) action: &'a EngineAction,
    pub(super) deadline: Deadline,
}

pub(super) fn refresh_target(
    adapter: &dyn PlatformAdapter,
    live: &LiveApp,
    state: &mut LegacyAppState,
    refresh: TargetRefresh<'_>,
) -> Result<AppModel, EngineError> {
    match refresh.target {
        Target::Id { id } => {
            if !state.table.knows(*id) {
                return Err(locate::stale());
            }
            if can_skip_target_refresh(adapter, state, *id, refresh.action) {
                return state.history.latest().cloned().ok_or_else(locate::stale);
            }
            let window = state.window_for_node(*id);
            read_window::refresh_for_action(adapter, live, state, window, refresh.deadline).map_err(
                |error| {
                    if error.code == RefusalCode::WindowNotFound {
                        locate::stale()
                    } else {
                        error
                    }
                },
            )
        }
        Target::Locate { locator } => {
            locate_read::refresh(adapter, live, state, locator, refresh.deadline)
        }
        Target::Block { .. } => {
            let window = state
                .history
                .latest()
                .and_then(|model| locate::window_hint(model, &state.descriptions, refresh.target));
            read_window::refresh_action_or_default(adapter, live, state, window, refresh.deadline)
        }
    }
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
    if !model_walk::contains(model, id) {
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
        EngineAction::Drag { to } => match to {
            Target::Id { id: end } => {
                tokened_entry(state, *end) && model_walk::contains(model, *end)
            }
            _ => false,
        },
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
