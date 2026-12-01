use super::node_table::NodeTable;
use super::rebind_walk::{apply_renames, control_sites};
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
    if previous.truncated.is_some() || current.truncated.is_some() {
        return HashMap::new();
    }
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
    if renames.is_empty() {
        return renames;
    }
    let replacements = apply_renames(current, &renames, table);
    for (key, old) in replacements {
        table.rebind_key(&key, old);
    }
    for fresh in renames.keys() {
        table.forget(*fresh);
    }
    renames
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
