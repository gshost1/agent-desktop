use super::applier::Applier;
use super::apply_tree::{block_mut, model_item_mut, take_model_item};
use super::item_walk::item_id;
use crate::{BlockKind, Change, Control, Item, NodeId};
use std::mem::discriminant;

impl Applier {
    pub(crate) fn apply_element(&mut self, record: &Change) -> Result<(), String> {
        match record {
            Change::Added {
                parent,
                after,
                item,
            } => self.insert(*parent, *after, item.clone()),
            Change::Moved { id, parent, after } => {
                let item = self
                    .take_live(*id)
                    .ok_or_else(|| format!("moved item {} not found", id.0))?;
                self.insert(*parent, *after, item)
            }
            Change::Removed { id, item } => self.remove(*id, item),
            Change::Replaced { id, item } => self.replace(*id, item),
            Change::BlockMeta {
                id,
                kind,
                label,
                rows_below,
            } => self.block_meta(*id, kind, label, *rows_below),
            Change::Text { id, old, new } => self.retext(*id, old, new),
            Change::Value { id, old, new } => {
                let control = self.control_mut(*id)?;
                if &control.value != old {
                    return Err(format!(
                        "control {} value is {:?}, not {old:?}",
                        id.0, control.value
                    ));
                }
                control.value = new.clone();
                Ok(())
            }
            Change::States { id, added, removed } => {
                let control = self.control_mut(*id)?;
                control
                    .state
                    .states
                    .retain(|state| !removed.contains(state));
                control.state.states.extend(added.iter().cloned());
                control.state.states.sort();
                control.state.states.dedup();
                Ok(())
            }
            other => Err(format!("{other:?} is not an element record")),
        }
    }

    fn take_live(&mut self, id: NodeId) -> Option<Item> {
        let removals = self.removal_filter();
        take_model_item(&mut self.model, id, &|item| !removals(item))
    }

    fn insert(&mut self, parent: NodeId, after: Option<NodeId>, item: Item) -> Result<(), String> {
        let removals = self.removal_filter();
        let block = block_mut(&mut self.model, parent)
            .ok_or_else(|| format!("parent {} not found", parent.0))?;
        let position = match after {
            None => 0,
            Some(after) => {
                let matches = |candidate: &Item| item_id(candidate) == after;
                let found = block
                    .items
                    .iter()
                    .position(|candidate| matches(candidate) && !removals(candidate))
                    .or_else(|| block.items.iter().position(matches))
                    .ok_or_else(|| format!("sibling {} not found under {}", after.0, parent.0))?;
                found + 1
            }
        };
        block.items.insert(position, item);
        Ok(())
    }

    fn remove(&mut self, id: NodeId, expected: &Item) -> Result<(), String> {
        let variant = discriminant(expected);
        let held = take_model_item(&mut self.model, id, &|item| discriminant(item) == variant)
            .ok_or_else(|| format!("removed item {} not found", id.0))?;
        if &held != expected {
            return Err(format!("removed item {} does not match the model", id.0));
        }
        Ok(())
    }

    fn replace(&mut self, id: NodeId, item: &Item) -> Result<(), String> {
        if !matches!(item, Item::Control(control) if control.id == id) {
            return Err(format!(
                "replacement for {} is not a control with that id",
                id.0
            ));
        }
        let removals = self.removal_filter();
        let held = model_item_mut(&mut self.model, id, &|candidate| {
            matches!(candidate, Item::Control(_)) && !removals(candidate)
        })
        .ok_or_else(|| format!("replaced control {} not found", id.0))?;
        *held = item.clone();
        Ok(())
    }

    fn block_meta(
        &mut self,
        id: NodeId,
        kind: &BlockKind,
        label: &Option<String>,
        rows_below: Option<u32>,
    ) -> Result<(), String> {
        let block =
            block_mut(&mut self.model, id).ok_or_else(|| format!("block {} not found", id.0))?;
        block.kind = kind.clone();
        block.label = label.clone();
        block.rows_below = rows_below;
        Ok(())
    }

    fn retext(&mut self, id: NodeId, old: &str, new: &str) -> Result<(), String> {
        match model_item_mut(&mut self.model, id, &|item| matches!(item, Item::Text(_))) {
            Some(Item::Text(text)) if text.text == old => {
                text.text = new.to_string();
                Ok(())
            }
            Some(_) => Err(format!("text {} does not read {old:?}", id.0)),
            None => Err(format!("text {} not found", id.0)),
        }
    }

    fn control_mut(&mut self, id: NodeId) -> Result<&mut Control, String> {
        let removals = self.removal_filter();
        match model_item_mut(&mut self.model, id, &|item| {
            matches!(item, Item::Control(_)) && !removals(item)
        }) {
            Some(Item::Control(control)) => Ok(control),
            _ => Err(format!("control {} not found", id.0)),
        }
    }
}
