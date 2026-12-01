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
    let refreshed: HashSet<_> = refs.iter().map(|binding| binding.id).collect();
    state
        .refs
        .retain(|binding| cached.contains(&binding.id) && !refreshed.contains(&binding.id));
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
