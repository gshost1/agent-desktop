use super::{
    app_state::LegacyAppState, locator_description::LocatorDescription, model_walk,
    ref_binding::RefBinding,
};
use crate::{AppModel, Item, NodeId};
use std::collections::{BTreeMap, HashSet};

pub(super) fn update(
    state: &mut LegacyAppState,
    model: &AppModel,
    refreshed_roots: &HashSet<NodeId>,
    refs: Vec<RefBinding>,
    descriptions: BTreeMap<NodeId, LocatorDescription>,
) {
    let mut cached = HashSet::new();
    let menubar = model.menubar.as_ref().map(|bar| bar.id);
    model_walk::visit(model, |window, _, node| {
        if window
            .or(menubar)
            .is_some_and(|id| !refreshed_roots.contains(&id))
        {
            cached.insert(node.id());
        }
    });
    let unread_windows: HashSet<_> = state
        .windows
        .iter()
        .filter(|binding| {
            !refreshed_roots.contains(&binding.id)
                && model.windows.iter().any(|window| window.id == binding.id)
        })
        .map(|binding| binding.window_id.as_str())
        .collect();
    let refreshed: HashSet<_> = refs.iter().map(|binding| binding.id).collect();
    state.refs.retain(|binding| {
        !refreshed.contains(&binding.id)
            && (cached.contains(&binding.id)
                || binding
                    .entry
                    .source
                    .source_window_id
                    .as_deref()
                    .is_some_and(|key| unread_windows.contains(key)))
    });
    state.refs.extend(refs);
    state.descriptions.retain(|id, _| cached.contains(id));
    state.descriptions.extend(descriptions);
}

pub(super) fn preserve_rebound(items: &mut [Item], rebound: &HashSet<NodeId>) {
    for item in items {
        match item {
            Item::Block(block) => preserve_rebound(&mut block.items, rebound),
            Item::Control(control) => control.rebound |= rebound.contains(&control.id),
            Item::Text(_) => {}
        }
    }
}
