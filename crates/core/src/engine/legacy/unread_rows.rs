use crate::engine::model::item_walk::item_id;
use crate::{AppModel, Block, BlockKind, Item, NodeId};
use std::collections::{HashMap, HashSet};

pub(super) fn preserve(previous: &AppModel, model: &mut AppModel) -> HashSet<NodeId> {
    let old = row_blocks(previous);
    let mut preserved = HashSet::new();
    for window in &mut model.windows {
        preserve_in_block(&mut window.body, &old, &mut preserved);
    }
    if let Some(menubar) = model.menubar.as_mut() {
        preserve_in_block(menubar, &old, &mut preserved);
    }
    preserved
}

fn row_blocks(model: &AppModel) -> HashMap<NodeId, Block> {
    let mut blocks = HashMap::new();
    for window in &model.windows {
        collect_row_blocks(&window.body, &mut blocks);
    }
    if let Some(menubar) = &model.menubar {
        collect_row_blocks(menubar, &mut blocks);
    }
    blocks
}

fn collect_row_blocks(block: &Block, blocks: &mut HashMap<NodeId, Block>) {
    if row_container(block) && !block.items.is_empty() {
        blocks.entry(block.id).or_insert_with(|| block.clone());
    }
    for item in &block.items {
        if let Item::Block(inner) = item {
            collect_row_blocks(inner, blocks);
        }
    }
}

fn preserve_in_block(
    block: &mut Block,
    old: &HashMap<NodeId, Block>,
    preserved: &mut HashSet<NodeId>,
) {
    if row_container(block)
        && block.items.is_empty()
        && let Some(rows_below) = block.rows_below
        && let Some(before) = old.get(&block.id)
    {
        let items = before.items.clone();
        collect_item_ids(&items, preserved);
        preserved.insert(block.id);
        block.items = items;
        block.rows_below = Some(rows_below);
        return;
    }
    for item in &mut block.items {
        if let Item::Block(inner) = item {
            preserve_in_block(inner, old, preserved);
        }
    }
}

fn row_container(block: &Block) -> bool {
    match &block.kind {
        BlockKind::List | BlockKind::Table | BlockKind::Outline | BlockKind::Row => true,
        BlockKind::Other(role) => crate::tree::roles::is_row_container_role(role),
        _ => false,
    }
}

fn collect_item_ids(items: &[Item], ids: &mut HashSet<NodeId>) {
    for item in items {
        ids.insert(item_id(item));
        if let Item::Block(block) = item {
            collect_item_ids(&block.items, ids);
        }
    }
}

#[cfg(test)]
#[path = "unread_rows_tests.rs"]
mod tests;
