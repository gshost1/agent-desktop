use super::{action_for, app_state::LegacyAppState};
use crate::actions::capability::{SCROLL, contains};
use crate::tree::state::{HIDDEN, has_state};
use crate::{AppModel, Block, BlockKind, EngineError, Item, NodeId, RefEntry};

pub(super) struct ScrollDispatch<'a> {
    pub(super) entry: &'a RefEntry,
    pub(super) window: bool,
}

/// The block kinds that scroll their content: collections, web areas, and the platform's scroll areas and
/// regions. A labelled scroll target is chosen from these; an untargeted window scroll needs only one live
/// scroll-capable seed, because the platform adapter ranks the window's live scroll areas.
pub(super) fn is_scrollable_block(kind: &BlockKind) -> bool {
    match kind {
        BlockKind::List | BlockKind::Table | BlockKind::Outline | BlockKind::WebArea => true,
        BlockKind::Other(role) => matches!(role.as_str(), "region" | "scrollarea"),
        _ => false,
    }
}

pub(super) fn main_area(
    model: &AppModel,
    state: &LegacyAppState,
    window: NodeId,
) -> Result<NodeId, EngineError> {
    model
        .windows
        .iter()
        .find(|candidate| candidate.id == window)
        .and_then(|window| first_scroll_ref(&window.body, state))
        .ok_or_else(|| action_for::unsupported("Window has no scrollable area"))
}

fn first_scroll_ref(block: &Block, state: &LegacyAppState) -> Option<NodeId> {
    let entry = state.entry(block.id);
    if entry.is_some_and(|entry| has_state(&entry.capabilities.states, HIDDEN)) {
        return None;
    }
    if entry.is_some_and(|entry| contains(&entry.capabilities.available_actions, SCROLL)) {
        return Some(block.id);
    }
    for item in &block.items {
        let found = match item {
            Item::Block(child) => first_scroll_ref(child, state),
            Item::Control(control) if control.state.visible => state
                .entry(control.id)
                .filter(|entry| contains(&entry.capabilities.available_actions, SCROLL))
                .map(|_| control.id),
            _ => None,
        };
        if found.is_some() {
            return found;
        }
    }
    None
}
