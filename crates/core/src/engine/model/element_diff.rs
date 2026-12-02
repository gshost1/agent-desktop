use super::item_walk::{for_each_item, item_id};
use super::longest_increasing::longest_increasing;
use super::model_index::{ModelIndex, container_bodies};
use crate::{AppModel, Block, BlockKind, Change, Control, Item, NodeId};
use std::collections::HashSet;
use std::mem::discriminant;

/// The record builder for one pair of models: which ids are retained, and the records found so far.
pub(crate) struct ElementDiff<'a> {
    old: ModelIndex<'a>,
    new: ModelIndex<'a>,
    pub records: Vec<Change>,
}

fn states_after(old: &Control, added: &[String], removed: &[String]) -> Vec<String> {
    let mut states: Vec<String> = old
        .state
        .states
        .iter()
        .filter(|state| !removed.contains(state))
        .chain(added)
        .cloned()
        .collect();
    states.sort();
    states.dedup();
    states
}

fn identity_changed(old: &Control, new: &Control) -> bool {
    old.role != new.role
        || old.name != new.name
        || old.stable != new.stable
        || old.rebound != new.rebound
        || old.state.options != new.state.options
        || old.state.actions != new.state.actions
        || old.state.visible != new.state.visible
}

fn sorted_difference(from: &[String], without: &[String]) -> Vec<String> {
    let mut difference: Vec<String> = from
        .iter()
        .filter(|state| !without.contains(state))
        .cloned()
        .collect();
    difference.sort();
    difference.dedup();
    difference
}

fn row_container(kind: &BlockKind) -> bool {
    match kind {
        BlockKind::List | BlockKind::Table | BlockKind::Outline | BlockKind::Row => true,
        BlockKind::Other(role) => crate::tree::roles::is_row_container_role(role),
        _ => false,
    }
}

fn rows_unread(block: &Block) -> bool {
    row_container(&block.kind) && block.rows_below.is_some() && block.items.is_empty()
}

impl<'a> ElementDiff<'a> {
    pub(crate) fn new(old: &'a AppModel, new: &'a AppModel) -> Self {
        Self {
            old: ModelIndex::build(old),
            new: ModelIndex::build(new),
            records: Vec::new(),
        }
    }

    pub(crate) fn has_old_container(&self, id: NodeId) -> bool {
        self.old.containers.contains_key(&id)
    }

    /// An id both models hold as the same variant, outside a window that closed.
    pub(crate) fn retained(&self, id: NodeId) -> bool {
        match (self.old.slots.get(&id), self.new.slots.get(&id)) {
            (Some(old), Some(new)) => {
                discriminant(old.item) == discriminant(new.item)
                    && self.new.containers.contains_key(&old.container)
            }
            _ => false,
        }
    }

    fn survives(&self, parent: NodeId) -> bool {
        (self.old.containers.contains_key(&parent) && self.new.containers.contains_key(&parent))
            || self.retained(parent)
    }

    /// The item without its retained descendants, which arrive or leave by `Moved` records.
    pub(crate) fn prune(&self, item: &Item) -> Item {
        match item {
            Item::Block(block) => Item::Block(self.prune_block(block)),
            other => other.clone(),
        }
    }

    pub(crate) fn prune_block(&self, block: &Block) -> Block {
        Block {
            id: block.id,
            kind: block.kind.clone(),
            label: block.label.clone(),
            items: block
                .items
                .iter()
                .filter(|child| !self.retained(item_id(child)))
                .map(|child| self.prune(child))
                .collect(),
            rows_below: block.rows_below,
        }
    }

    fn rows_unread_container(&self, id: NodeId) -> bool {
        let block = |slot: Option<&super::item_slot::ItemSlot<'a>>| match slot.map(|slot| slot.item)
        {
            Some(Item::Block(block)) => rows_unread(block),
            _ => false,
        };
        block(self.old.slots.get(&id)) || block(self.new.slots.get(&id))
    }

    fn fixed_ids(&self, parent: NodeId, items: &[Item]) -> HashSet<NodeId> {
        let candidates: Vec<(NodeId, usize)> = items
            .iter()
            .map(item_id)
            .filter(|id| self.retained(*id))
            .filter_map(|id| {
                let slot = self.old.slots.get(&id)?;
                (slot.parent == parent).then_some((id, slot.index))
            })
            .collect();
        let positions: Vec<usize> = candidates.iter().map(|(_, index)| *index).collect();
        longest_increasing(&positions)
            .into_iter()
            .map(|position| candidates[position].0)
            .collect()
    }

    fn block_meta(&mut self, old: &Block, new: &Block, id: NodeId) {
        if old.kind != new.kind || old.label != new.label || old.rows_below != new.rows_below {
            self.records.push(Change::BlockMeta {
                id,
                kind: new.kind.clone(),
                label: new.label.clone(),
                rows_below: new.rows_below,
            });
        }
    }

    fn control_records(&mut self, old: &Control, new: &Control, item: &Item) {
        let added = sorted_difference(&new.state.states, &old.state.states);
        let removed = sorted_difference(&old.state.states, &new.state.states);
        if identity_changed(old, new) || states_after(old, &added, &removed) != new.state.states {
            self.records.push(Change::Replaced {
                id: new.id,
                item: item.clone(),
            });
            return;
        }
        if old.value != new.value {
            self.records.push(Change::Value {
                id: new.id,
                old: old.value.clone(),
                new: new.value.clone(),
            });
        }
        if !added.is_empty() || !removed.is_empty() {
            self.records.push(Change::States {
                id: new.id,
                added,
                removed,
            });
        }
    }

    fn update_records(&mut self, old: &Item, new: &Item) {
        match (old, new) {
            (Item::Control(old), Item::Control(control)) => self.control_records(old, control, new),
            (Item::Block(old), Item::Block(block)) => self.block_meta(old, block, block.id),
            (Item::Text(old), Item::Text(text)) if old.text != text.text => {
                self.records.push(Change::Text {
                    id: text.id,
                    old: old.text.clone(),
                    new: text.text.clone(),
                });
            }
            _ => {}
        }
    }

    fn walk(&mut self, parent: NodeId, items: &'a [Item], parent_fresh: bool) {
        if self.rows_unread_container(parent) {
            return;
        }
        let fixed = if parent_fresh {
            HashSet::new()
        } else {
            self.fixed_ids(parent, items)
        };
        let mut after = None;
        for item in items {
            let id = item_id(item);
            let retained = self.retained(id);
            if retained {
                if let Some(old) = self.old.slots.get(&id).map(|slot| slot.item) {
                    self.update_records(old, item);
                }
                if !fixed.contains(&id) {
                    self.records.push(Change::Moved { id, parent, after });
                }
            } else if !parent_fresh {
                self.records.push(Change::Added {
                    parent,
                    after,
                    item: self.prune(item),
                });
            }
            if let Item::Block(block) = item {
                self.walk(block.id, &block.items, !retained);
            }
            after = Some(id);
        }
    }

    /// Added, Replaced, BlockMeta, Text, Value, States and Moved records, element by element in new document order.
    pub(crate) fn element_records(&mut self, new: &'a AppModel) {
        for (container, body) in container_bodies(new) {
            let opened = !self.has_old_container(container);
            if let Some(old_body) = self.old.containers.get(&container).copied()
                && !opened
            {
                self.block_meta(old_body, body, container);
            }
            self.walk(container, &body.items, opened);
        }
    }

    /// One `Removed` per top-most removed item, in old document order, after every move out of it.
    pub(crate) fn removed_records(&mut self, old: &'a AppModel) {
        let mut removed = Vec::new();
        for (container, body) in container_bodies(old) {
            if !self.new.containers.contains_key(&container) {
                continue;
            }
            for_each_item(container, &body.items, &mut |parent, _, item| {
                let id = item_id(item);
                if !self.rows_unread_container(parent)
                    && !self.retained(id)
                    && self.survives(parent)
                {
                    removed.push(Change::Removed {
                        id,
                        item: self.prune(item),
                    });
                }
            });
        }
        self.records.extend(removed);
    }
}
