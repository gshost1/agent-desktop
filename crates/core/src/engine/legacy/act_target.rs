use super::{
    action_for, app_state::LegacyAppState, live_app::LiveApp, locate, locate_read, model_walk,
    read_window,
};
use crate::{
    AppModel, Deadline, EngineAction, EngineError, NodeId, PlatformAdapter, RefusalCode, ScrollTo,
    Target,
};

pub(super) fn refresh_target(
    adapter: &dyn PlatformAdapter,
    live: &LiveApp,
    state: &mut LegacyAppState,
    target: &Target,
    deadline: Deadline,
) -> Result<AppModel, EngineError> {
    match target {
        Target::Id { id } => {
            if !state.table.knows(*id) {
                return Err(locate::stale());
            }
            let window = state.window_for_node(*id);
            read_window::refresh_for_action(adapter, live, state, window, deadline).map_err(
                |error| {
                    if error.code == RefusalCode::WindowNotFound {
                        locate::stale()
                    } else {
                        error
                    }
                },
            )
        }
        Target::Locate { locator } => locate_read::refresh(adapter, live, state, locator, deadline),
        Target::Block { .. } => {
            let window = state
                .history
                .latest()
                .and_then(|model| locate::window_hint(model, &state.descriptions, target));
            read_window::refresh_action_or_default(adapter, live, state, window, deadline)
        }
    }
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
