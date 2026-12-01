use super::apply::check_net;
use super::apply_error::ApplyError;
use super::item_walk::item_id;
use crate::{AppModel, Change, Item, NodeId};
use std::collections::{HashMap, HashSet};
use std::mem::{Discriminant, discriminant};

type OldRanges = HashMap<NodeId, (usize, usize)>;
type Removals<'a> = (
    &'a OldRanges,
    &'a [(NodeId, usize)],
    &'a HashMap<NodeId, usize>,
);

fn collect_item_ids(item: &Item, index: usize, out: &mut HashMap<NodeId, usize>) {
    out.insert(item_id(item), index);
    if let Item::Block(block) = item {
        for child in &block.items {
            collect_item_ids(child, index, out);
        }
    }
}

fn collect_old_ranges(items: &[Item], next: &mut usize, out: &mut HashMap<NodeId, (usize, usize)>) {
    for item in items {
        let start = *next;
        *next += 1;
        if let Item::Block(block) = item {
            collect_old_ranges(&block.items, next, out);
        }
        out.insert(item_id(item), (start, *next));
    }
}

fn build_old_ranges(old: &AppModel) -> HashMap<NodeId, (usize, usize)> {
    let mut ranges = HashMap::new();
    let mut next = 0;
    for window in &old.windows {
        let start = next;
        next += 1;
        collect_old_ranges(&window.body.items, &mut next, &mut ranges);
        ranges.insert(window.id, (start, next));
    }
    if let Some(menubar) = &old.menubar {
        let start = next;
        next += 1;
        collect_old_ranges(&menubar.items, &mut next, &mut ranges);
        ranges.insert(menubar.id, (start, next));
    }
    ranges
}

fn old_contains(ranges: &HashMap<NodeId, (usize, usize)>, root: NodeId, id: NodeId) -> bool {
    ranges
        .get(&root)
        .zip(ranges.get(&id))
        .is_some_and(|(&(r_start, r_end), &(i_start, _))| (r_start..r_end).contains(&i_start))
}

/// Whether `id` still sits inside the removed block `root` when its `Removed` at `removed_at` applies: it did in
/// the old model, and no ancestor of it inside `root` was moved out by an earlier record.
fn inside_at_removal(removals: Removals<'_>, root: NodeId, removed_at: usize, id: NodeId) -> bool {
    let (ranges, _, moved_at) = removals;
    old_contains(ranges, root, id)
        && !moved_at.iter().any(|(&moved, &at)| {
            at < removed_at
                && moved != root
                && old_contains(ranges, root, moved)
                && old_contains(ranges, moved, id)
        })
}

fn window_rank(record: &Change) -> Option<u8> {
    match record {
        Change::WindowOpened { .. } => Some(0),
        Change::WindowClosed { .. } => Some(1),
        Change::WindowMeta { .. } => Some(2),
        Change::Title { .. } => Some(3),
        Change::MenuClosed { .. } => Some(4),
        Change::MenuOpened { .. } => Some(5),
        Change::Truncated { .. } => Some(6),
        _ => None,
    }
}

fn check_sections(records: &[Change]) -> Result<(), ApplyError> {
    let mut past_window = false;
    let mut last_window_rank: Option<u8> = None;
    let mut saw_focus = false;
    for (index, record) in records.iter().enumerate() {
        if saw_focus {
            return Err(ApplyError {
                index,
                message: "Focus must be the last record".to_string(),
            });
        }
        if let Some(rank) = window_rank(record) {
            if past_window {
                return Err(ApplyError {
                    index,
                    message: "window-level record after element records".to_string(),
                });
            }
            if let Some(prev) = last_window_rank
                && rank < prev
            {
                return Err(ApplyError {
                    index,
                    message: "window-level records out of canonical order".to_string(),
                });
            }
            last_window_rank = Some(rank);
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

fn check_unique_titles(records: &[Change]) -> Result<(), ApplyError> {
    let mut seen: HashSet<NodeId> = HashSet::new();
    for (index, record) in records.iter().enumerate() {
        if let Change::Title { window, .. } = record
            && !seen.insert(*window)
        {
            return Err(ApplyError {
                index,
                message: format!("duplicate Title for window {}", window.0),
            });
        }
    }
    Ok(())
}

/// Whether removing `inner` repeats part of `outer`'s removal: `inner` sat inside `outer` in the old model and
/// neither it nor an ancestor of it inside `outer` leaves through a `Moved` anywhere in the set.
fn nested_in(removals: Removals<'_>, outer: NodeId, inner: NodeId) -> bool {
    let (ranges, _, moved_at) = removals;
    old_contains(ranges, outer, inner)
        && !moved_at.keys().any(|&moved| {
            moved != outer
                && old_contains(ranges, outer, moved)
                && old_contains(ranges, moved, inner)
        })
}

fn check_nested_removals(removals: Removals<'_>) -> Result<(), ApplyError> {
    let (_, removed_roots, _) = removals;
    for &(outer_id, outer_idx) in removed_roots {
        for &(inner_id, inner_idx) in removed_roots {
            if outer_idx != inner_idx && nested_in(removals, outer_id, inner_id) {
                return Err(ApplyError {
                    index: inner_idx.max(outer_idx),
                    message: format!(
                        "removed item {} is inside removed block {}",
                        inner_id.0, outer_id.0
                    ),
                });
            }
        }
    }
    Ok(())
}

/// Checks the net rule, section order, and dependency order of `records` against `old`.
pub(crate) fn check_order(old: &AppModel, records: &[Change]) -> Result<(), ApplyError> {
    check_net(records)?;
    check_sections(records)?;
    check_unique_titles(records)?;
    check_added_then_removed(records)?;

    let old_ranges = build_old_ranges(old);
    let mut added_at: HashMap<NodeId, usize> = HashMap::new();
    let mut removed_roots: Vec<(NodeId, usize)> = Vec::new();
    let mut moved_ids: HashSet<NodeId> = HashSet::new();
    let mut moved_at: HashMap<NodeId, usize> = HashMap::new();

    for (index, record) in records.iter().enumerate() {
        match record {
            Change::Added { item, .. } => collect_item_ids(item, index, &mut added_at),
            Change::Removed { id, .. } => removed_roots.push((*id, index)),
            Change::Moved { id, .. } => {
                moved_ids.insert(*id);
                moved_at.entry(*id).or_insert(index);
            }
            _ => {}
        }
    }

    check_nested_removals((&old_ranges, &removed_roots, &moved_at))?;

    for (index, record) in records.iter().enumerate() {
        match record {
            Change::Added { parent, after, .. } => {
                check_parent_order(index, *parent, &added_at)?;
                if let Some(anchor) = after {
                    check_anchor_order(
                        index,
                        *anchor,
                        &added_at,
                        &moved_ids,
                        (&old_ranges, &removed_roots, &moved_at),
                    )?;
                }
            }
            Change::Moved { id, parent, after } => {
                for &(rem_id, rem_idx) in &removed_roots {
                    let removals = (&old_ranges, removed_roots.as_slice(), &moved_at);
                    if index > rem_idx && inside_at_removal(removals, rem_id, rem_idx, *id) {
                        return Err(ApplyError {
                            index,
                            message: format!(
                                "moved item {} appears after its enclosing Removed at {rem_idx}",
                                id.0
                            ),
                        });
                    }
                }
                check_parent_order(index, *parent, &added_at)?;
                if let Some(anchor) = after {
                    check_anchor_order(
                        index,
                        *anchor,
                        &added_at,
                        &moved_ids,
                        (&old_ranges, &removed_roots, &moved_at),
                    )?;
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
    moved_ids: &HashSet<NodeId>,
    removals: Removals<'_>,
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
    if !anchor_survives {
        let (_, removed_roots, _) = removals;
        for &(rem_id, rem_idx) in removed_roots {
            if index > rem_idx && inside_at_removal(removals, rem_id, rem_idx, anchor) {
                return Err(ApplyError {
                    index,
                    message: format!(
                        "placed after removed anchor {} after its Removed at {rem_idx}",
                        anchor.0
                    ),
                });
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "check_order_tests.rs"]
mod tests;
