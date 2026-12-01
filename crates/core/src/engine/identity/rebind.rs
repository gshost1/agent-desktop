use super::node_table::NodeTable;
use super::rebind_walk::{apply_renames, control_sites};
use crate::{AppModel, NodeId};
use std::collections::{HashMap, HashSet};

/// Keeps an id across a re-read when a control vanished and exactly one control with the same parent, role
/// and unique stable key appeared in its place. Returns how many controls were rebound.
pub(crate) fn rebind(previous: &AppModel, current: &mut AppModel, table: &mut NodeTable) -> usize {
    let before = control_sites(previous);
    let after = control_sites(current);
    let before_ids: HashSet<NodeId> = before.iter().map(|site| site.id).collect();
    let after_ids: HashSet<NodeId> = after.iter().map(|site| site.id).collect();
    let mut renames: HashMap<NodeId, NodeId> = HashMap::new();
    for fresh in after.iter().filter(|site| !before_ids.contains(&site.id)) {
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
        return 0;
    }
    let aliases = apply_renames(current, &renames, table);
    for (key, old) in aliases {
        table.alias(&key, old);
    }
    for fresh in renames.keys() {
        table.forget(*fresh);
    }
    renames.len()
}

#[cfg(test)]
#[path = "rebind_tests.rs"]
mod tests;
