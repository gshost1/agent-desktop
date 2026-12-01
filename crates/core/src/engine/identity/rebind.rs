use super::node_table::NodeTable;
use super::rebind_walk::{apply_renames, control_sites, held_blocks};
use crate::engine::model::Projection;
use crate::{AppModel, NodeId};
use std::collections::{HashMap, HashSet};

/// Keeps an id across a re-read when a control vanished and exactly one control with the same parent, role
/// and unique stable key appeared in its place. Returns the `fresh_id -> old_id` renames applied.
pub(crate) fn rebind(
    previous: &AppModel,
    current: &mut AppModel,
    table: &mut NodeTable,
) -> HashMap<NodeId, NodeId> {
    let mut all = HashMap::new();
    if previous.truncated.is_some() || current.truncated.is_some() {
        return all;
    }
    for _ in 0..MAX_PASSES {
        let mut renames = control_renames(previous, current);
        held_renames(previous, current, &mut renames);
        if renames.is_empty() {
            break;
        }
        let replacements = apply_renames(current, &renames, table);
        for (key, old) in replacements {
            table.rebind_key(&key, old);
        }
        for fresh in renames.keys() {
            table.forget(*fresh);
        }
        all.extend(renames);
    }
    all
}

/// Each pass can only pair controls whose parent already kept its id, so a rebound holder's contents pair on the
/// next pass; nesting deeper than this is left to fresh ids.
const MAX_PASSES: usize = 8;

fn control_renames(previous: &AppModel, current: &AppModel) -> HashMap<NodeId, NodeId> {
    let before = control_sites(previous);
    let after = control_sites(current);
    let before_ids: HashSet<NodeId> = before.iter().map(|site| site.id).collect();
    let after_ids: HashSet<NodeId> = after.iter().map(|site| site.id).collect();
    let mut renames: HashMap<NodeId, NodeId> = HashMap::new();
    for fresh in after.iter().filter(|site| !before_ids.contains(&site.id)) {
        if fresh.ambiguous {
            continue;
        }
        let departed: Vec<_> = before
            .iter()
            .filter(|site| !after_ids.contains(&site.id) && site.same_slot(fresh))
            .collect();
        let successors = after.iter().filter(|site| site.same_slot(fresh)).count();
        if let [only] = departed.as_slice()
            && !only.ambiguous
            && successors == 1
        {
            renames.insert(fresh.id, only.id);
        }
    }
    renames
}

/// A rebound control's held block takes the id the same owner's held block had before, so its contents keep
/// their parent and can pair on the next pass.
fn held_renames(previous: &AppModel, current: &AppModel, renames: &mut HashMap<NodeId, NodeId>) {
    let before: HashMap<NodeId, NodeId> = held_blocks(previous).into_iter().collect();
    let held_now = held_blocks(current);
    let in_use: HashSet<NodeId> = held_now.iter().map(|(_, id)| *id).collect();
    for (owner, id) in held_now {
        let old_owner = renames.get(&owner).copied().unwrap_or(owner);
        if let Some(&old_id) = before.get(&old_owner)
            && old_id != id
            && !in_use.contains(&old_id)
            && !renames.contains_key(&id)
        {
            renames.insert(id, old_id);
        }
    }
}

/// Rebinds `current.model` against `previous` and rewrites `current.refs` and `current.descriptions` to follow the rebound ids.
pub(crate) fn rebind_projection(
    previous: &AppModel,
    current: &mut Projection,
    table: &mut NodeTable,
) -> HashMap<NodeId, NodeId> {
    let renames = rebind(previous, &mut current.model, table);
    if !renames.is_empty() {
        for (id, _) in &mut current.refs {
            if let Some(&old) = renames.get(id) {
                *id = old;
            }
        }
        for (id, _) in &mut current.descriptions {
            if let Some(&old) = renames.get(id) {
                *id = old;
            }
        }
    }
    renames
}

#[cfg(test)]
#[path = "rebind_tests.rs"]
mod tests;
