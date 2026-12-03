use super::{
    app_state::LegacyAppState, locator_description::LocatorDescription, model_walk,
    ref_binding::RefBinding,
};
use crate::{AppModel, Item, NodeId};
use std::collections::{BTreeMap, HashSet};

pub(super) struct RootFreshness {
    pub(super) refreshed: HashSet<NodeId>,
    pub(super) incomplete: HashSet<NodeId>,
}

pub(super) fn update(
    state: &mut LegacyAppState,
    model: &AppModel,
    roots: &RootFreshness,
    refs: Vec<RefBinding>,
    descriptions: BTreeMap<NodeId, LocatorDescription>,
) {
    let mut cached = HashSet::new();
    let menubar = model.menubar.as_ref().map(|bar| bar.id);
    model_walk::visit(model, |window, _, node| {
        if window
            .or(menubar)
            .is_some_and(|id| !roots.refreshed.contains(&id))
        {
            cached.insert(node.id());
        }
    });
    let unread_windows: HashSet<_> = state
        .windows
        .iter()
        .filter(|binding| {
            !roots.refreshed.contains(&binding.id)
                && model.windows.iter().any(|window| window.id == binding.id)
        })
        .map(|binding| binding.window_id.as_str())
        .collect();
    let incomplete_windows: HashSet<_> = state
        .windows
        .iter()
        .filter(|binding| roots.incomplete.contains(&binding.id))
        .map(|binding| binding.window_id.as_str())
        .collect();
    let incomplete_nodes: HashSet<_> = state
        .refs
        .iter()
        .filter(|binding| {
            binding
                .entry
                .source
                .source_window_id
                .as_deref()
                .is_some_and(|key| incomplete_windows.contains(key))
                || state
                    .window_for_node(binding.id)
                    .is_some_and(|window| roots.incomplete.contains(&window))
        })
        .map(|binding| binding.id)
        .collect();
    let refreshed: HashSet<_> = refs.iter().map(|binding| binding.id).collect();
    state.refs.retain(|binding| {
        !refreshed.contains(&binding.id)
            && (cached.contains(&binding.id)
                || incomplete_nodes.contains(&binding.id)
                || binding
                    .entry
                    .source
                    .source_window_id
                    .as_deref()
                    .is_some_and(|key| unread_windows.contains(key)))
    });
    state.refs.extend(refs);
    state
        .descriptions
        .retain(|id, _| cached.contains(id) || incomplete_nodes.contains(id));
    state.descriptions.extend(descriptions);
}

/// Merges evidence from a read that is only locator evidence. Existing ids
/// survive untouched; freshly observed ids replace only their own binding,
/// and descriptions outside the observed rows are never cleared.
pub(super) fn upsert_ephemeral(
    state: &mut LegacyAppState,
    model: &AppModel,
    refs: Vec<RefBinding>,
    descriptions: BTreeMap<NodeId, LocatorDescription>,
) {
    let mut observed = HashSet::new();
    model_walk::visit(model, |_, _, node| {
        observed.insert(node.id());
    });
    let described: HashSet<_> = descriptions.keys().copied().collect();
    for binding in refs {
        match state
            .refs
            .iter_mut()
            .find(|existing| existing.id == binding.id)
        {
            Some(existing) => *existing = binding,
            None => state.refs.push(binding),
        }
    }
    state
        .descriptions
        .retain(|id, _| !observed.contains(id) || described.contains(id));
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

#[cfg(test)]
#[path = "merge_refs_tests.rs"]
mod tests;
