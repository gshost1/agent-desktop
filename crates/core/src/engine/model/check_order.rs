use super::apply::check_net;
use super::apply_error::ApplyError;
use super::item_walk::item_id;
use crate::{Change, Item, NodeId};
use std::collections::{HashMap, HashSet};
use std::mem::{Discriminant, discriminant};

fn collect_item_ids(item: &Item, index: usize, out: &mut HashMap<NodeId, usize>) {
    out.insert(item_id(item), index);
    if let Item::Block(block) = item {
        for child in &block.items {
            collect_item_ids(child, index, out);
        }
    }
}

fn is_window_level(record: &Change) -> bool {
    matches!(
        record,
        Change::WindowOpened { .. }
            | Change::WindowClosed { .. }
            | Change::WindowMeta { .. }
            | Change::Title { .. }
            | Change::MenuOpened { .. }
            | Change::MenuClosed { .. }
            | Change::Truncated { .. }
    )
}

fn check_sections(records: &[Change]) -> Result<(), ApplyError> {
    let mut past_window = false;
    let mut saw_focus = false;
    for (index, record) in records.iter().enumerate() {
        if saw_focus {
            return Err(ApplyError {
                index,
                message: "Focus must be the last record".to_string(),
            });
        }
        if is_window_level(record) {
            if past_window {
                return Err(ApplyError {
                    index,
                    message: "window-level record after element records".to_string(),
                });
            }
        } else if matches!(record, Change::Focus { .. }) {
            past_window = true;
            saw_focus = true;
        } else {
            past_window = true;
        }
    }
    Ok(())
}

fn check_added_then_removed(records: &[Change]) -> Result<(), ApplyError> {
    let mut added_variants: HashMap<NodeId, Discriminant<Item>> = HashMap::new();
    for record in records {
        if let Change::Added { item, .. } = record {
            added_variants.insert(item_id(item), discriminant(item));
        }
    }
    for (index, record) in records.iter().enumerate() {
        if let Change::Removed { id, item } = record
            && added_variants.get(id) == Some(&discriminant(item))
        {
            return Err(ApplyError {
                index,
                message: format!("item {} was both added and removed", id.0),
            });
        }
    }
    Ok(())
}

/// Checks the net rule, section order, and dependency order of `records`.
pub(crate) fn check_order(records: &[Change]) -> Result<(), ApplyError> {
    check_net(records)?;
    check_sections(records)?;
    check_added_then_removed(records)?;

    let mut added_at: HashMap<NodeId, usize> = HashMap::new();
    let mut removed_at: HashMap<NodeId, usize> = HashMap::new();
    let mut moved_ids: HashSet<NodeId> = HashSet::new();

    for (index, record) in records.iter().enumerate() {
        match record {
            Change::Added { item, .. } => collect_item_ids(item, index, &mut added_at),
            Change::Removed { item, .. } => collect_item_ids(item, index, &mut removed_at),
            Change::Moved { id, .. } => {
                moved_ids.insert(*id);
            }
            _ => {}
        }
    }

    for (index, record) in records.iter().enumerate() {
        match record {
            Change::Added { parent, after, .. } => {
                check_parent_order(index, *parent, &added_at)?;
                if let Some(anchor) = after {
                    check_anchor_order(index, *anchor, &added_at, &removed_at, &moved_ids)?;
                }
            }
            Change::Moved { id, parent, after } => {
                if let Some(&rem_idx) = removed_at.get(id)
                    && index > rem_idx
                {
                    return Err(ApplyError {
                        index,
                        message: format!(
                            "moved item {} appears after its enclosing Removed at {rem_idx}",
                            id.0
                        ),
                    });
                }
                check_parent_order(index, *parent, &added_at)?;
                if let Some(anchor) = after {
                    check_anchor_order(index, *anchor, &added_at, &removed_at, &moved_ids)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn check_parent_order(
    index: usize,
    parent: NodeId,
    added_at: &HashMap<NodeId, usize>,
) -> Result<(), ApplyError> {
    if let Some(&add_idx) = added_at.get(&parent)
        && add_idx > index
    {
        return Err(ApplyError {
            index,
            message: format!(
                "placed under parent {} before its Added at {add_idx}",
                parent.0
            ),
        });
    }
    Ok(())
}

fn check_anchor_order(
    index: usize,
    anchor: NodeId,
    added_at: &HashMap<NodeId, usize>,
    removed_at: &HashMap<NodeId, usize>,
    moved_ids: &HashSet<NodeId>,
) -> Result<(), ApplyError> {
    if let Some(&add_idx) = added_at.get(&anchor)
        && add_idx > index
    {
        return Err(ApplyError {
            index,
            message: format!("placed after {} before its Added at {add_idx}", anchor.0),
        });
    }
    let anchor_survives = moved_ids.contains(&anchor) || added_at.contains_key(&anchor);
    if !anchor_survives
        && let Some(&rem_idx) = removed_at.get(&anchor)
        && index > rem_idx
    {
        return Err(ApplyError {
            index,
            message: format!(
                "placed after removed anchor {} after its Removed at {rem_idx}",
                anchor.0
            ),
        });
    }
    Ok(())
}

#[cfg(test)]
#[path = "check_order_tests.rs"]
mod tests;
