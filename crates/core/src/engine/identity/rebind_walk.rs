use super::control_site::ControlSite;
use crate::engine::identity::node_table::NodeTable;
use crate::{AppModel, Block, Control, Item, NodeId};
use std::collections::HashMap;

/// Every control of the model with the id of the block that holds it; a window body counts as its window.
pub(crate) fn control_sites(model: &AppModel) -> Vec<ControlSite> {
    let mut sites = Vec::new();
    for window in &model.windows {
        collect(&window.body, window.id, &mut sites);
    }
    if let Some(menubar) = &model.menubar {
        collect(menubar, menubar.id, &mut sites);
    }
    sites
}

fn collect(block: &Block, parent: NodeId, sites: &mut Vec<ControlSite>) {
    for item in &block.items {
        match item {
            Item::Control(control) => sites.push(ControlSite {
                parent,
                id: control.id,
                role: control.role,
                key: control.stable.key.clone(),
                ambiguous: control.stable.ambiguous,
            }),
            Item::Block(inner) => collect(inner, inner.id, sites),
            Item::Text(_) => {}
        }
    }
}

/// Gives each control named in `renames` its old id and marks it rebound; returns the (new key, old id)
/// aliases to record in the table.
pub(crate) fn apply_renames(
    model: &mut AppModel,
    renames: &HashMap<NodeId, NodeId>,
    table: &NodeTable,
) -> Vec<(crate::engine::node_key::NodeKey, NodeId)> {
    let mut aliases = Vec::new();
    for window in &mut model.windows {
        rename_block(&mut window.body, renames, table, &mut aliases);
    }
    if let Some(menubar) = &mut model.menubar {
        rename_block(menubar, renames, table, &mut aliases);
    }
    if let Some(focused) = model.focused
        && let Some(old) = renames.get(&focused)
    {
        model.focused = Some(*old);
    }
    aliases
}

fn rename_block(
    block: &mut Block,
    renames: &HashMap<NodeId, NodeId>,
    table: &NodeTable,
    aliases: &mut Vec<(crate::engine::node_key::NodeKey, NodeId)>,
) {
    if let crate::BlockKind::Held { owner } = &mut block.kind
        && let Some(old) = renames.get(owner)
    {
        *owner = *old;
    }
    if let Some(old) = renames.get(&block.id) {
        if let Some(key) = table.key_of(block.id) {
            aliases.push((key.clone(), *old));
        }
        block.id = *old;
    }
    for item in &mut block.items {
        match item {
            Item::Control(control) => rename_control(control, renames, table, aliases),
            Item::Block(inner) => rename_block(inner, renames, table, aliases),
            Item::Text(_) => {}
        }
    }
}

fn rename_control(
    control: &mut Control,
    renames: &HashMap<NodeId, NodeId>,
    table: &NodeTable,
    aliases: &mut Vec<(crate::engine::node_key::NodeKey, NodeId)>,
) {
    let Some(old) = renames.get(&control.id) else {
        return;
    };
    if let Some(key) = table.key_of(control.id) {
        aliases.push((key.clone(), *old));
    }
    control.id = *old;
    control.rebound = true;
}

/// Every held block in the model as `(owner, block id)`.
pub(crate) fn held_blocks(model: &AppModel) -> Vec<(NodeId, NodeId)> {
    let mut found = Vec::new();
    for window in &model.windows {
        collect_held(&window.body, &mut found);
    }
    found
}

fn collect_held(block: &Block, found: &mut Vec<(NodeId, NodeId)>) {
    if let crate::BlockKind::Held { owner } = block.kind {
        found.push((owner, block.id));
    }
    for item in &block.items {
        if let Item::Block(inner) = item {
            collect_held(inner, found);
        }
    }
}
