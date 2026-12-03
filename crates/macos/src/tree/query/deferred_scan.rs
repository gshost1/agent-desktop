use super::{
    deferred_list::DeferredList,
    deferred_scan_read::{ScanNode, scan_node},
    traversal::LocatorTraversal,
};
use agent_desktop_core::{
    AdapterError, DeferredRowScan, DeferredScanOutcome, ObservedSubtree, ScanCandidate,
};

impl LocatorTraversal {
    pub(super) fn scan_rows(
        &mut self,
        mut list: DeferredList,
        scan: &DeferredRowScan,
    ) -> Result<(Vec<ObservedSubtree>, bool, Option<u32>), AdapterError> {
        if self.remaining_budget().is_none() {
            self.note_deadline_exhausted();
            self.arena.stats.reads.locator_scan = DeferredScanOutcome::Incomplete;
            self.rows_unread |= list.children.total_count > 0 || !list.children.complete;
            self.arena.drop_handles(list.children.elements.len());
            let total = u32::try_from(list.children.total_count)
                .ok()
                .filter(|count| *count > 0);
            return Ok((Vec::new(), false, total));
        }
        let mut targets = Vec::new();
        let mut scopes = Vec::new();
        let mut complete = list.children.complete && !list.children.truncated();
        let mut scanned_rows = 0_usize;
        let elements = std::mem::take(&mut list.children.elements);
        for (row_index, row) in elements.iter().enumerate() {
            if self.remaining_budget().is_none() {
                self.note_deadline_exhausted();
                complete = false;
                break;
            }
            let parent = list
                .role
                .as_deref()
                .map(|role| crate::tree::roles::ax_role_and_subrole_to_str(role, None));
            let node = scan_node(row, scan, self.deadline, &mut self.usage, parent);
            complete &= node.complete;
            collect_matches(&node, scan, &[row_index], &mut targets, &mut scopes);
            scanned_rows += 1;
            let tier_zero = targets
                .iter()
                .filter(|(_, rank, definite)| *rank == 0 && *definite)
                .count();
            if !scan.scoped() && scan.nth().is_none() && tier_zero >= 2 {
                break;
            }
        }
        let finished = scanned_rows == elements.len();
        let early_ambiguity = !scan.scoped()
            && scan.nth().is_none()
            && targets
                .iter()
                .filter(|(_, rank, definite)| *rank == 0 && *definite)
                .count()
                >= 2;
        complete &= finished || early_ambiguity;
        let scan_evidence_complete = complete;
        let targets = decisive_targets(&targets, scan);
        let hydrate = hydration_rows(&targets, &scopes, scan);
        let mut children = Vec::new();
        let mut hydration_complete = true;
        let total_count = list.children.total_count;
        let saved_ancestors = self.arena.replace_ancestor_path(list.ancestors);
        let saved_viewport = std::mem::replace(&mut self.context.window_bounds, list.viewport);
        for (row_index, row) in elements.into_iter().enumerate() {
            if !hydrate.contains(&row_index) {
                self.arena.drop_handles(1);
                continue;
            }
            let mut child_path = list.path.clone();
            child_path.push(children.len());
            let depths = (list.depths.0, list.depths.1.saturating_add(1));
            match self.visit(row, depths, &child_path)? {
                Some(subtree) => children.push(
                    subtree
                        .with_source_child_index(row_index)
                        .with_predecessors_complete(false),
                ),
                None => {
                    complete = false;
                    hydration_complete = false;
                }
            }
        }
        self.context.window_bounds = saved_viewport;
        self.arena.replace_ancestor_path(saved_ancestors);
        if early_ambiguity {
            self.note_scan_outcome(true, true);
        } else {
            self.note_scan_outcome(scan_evidence_complete && hydration_complete, false);
        }
        let omitted =
            children.len() < total_count || !list.children.complete || list.children.truncated();
        self.rows_unread |= omitted;
        let children_count = omitted
            .then(|| u32::try_from(total_count).ok())
            .flatten()
            .filter(|count| *count > 0);
        Ok((children, complete && !omitted, children_count))
    }

    pub(super) fn note_scan_outcome(&mut self, complete: bool, ambiguous: bool) {
        let outcome = if !complete {
            DeferredScanOutcome::Incomplete
        } else if ambiguous {
            DeferredScanOutcome::AmbiguousEarlyExit
        } else {
            DeferredScanOutcome::Complete
        };
        self.arena.stats.reads.locator_scan = match self.arena.stats.reads.locator_scan {
            DeferredScanOutcome::AmbiguousEarlyExit => DeferredScanOutcome::AmbiguousEarlyExit,
            DeferredScanOutcome::Incomplete => DeferredScanOutcome::Incomplete,
            _ => outcome,
        };
    }
}

pub(super) fn chrome_tier_zero(
    root: Option<&ObservedSubtree>,
    scan: &DeferredRowScan,
) -> Vec<Vec<usize>> {
    let mut matches = Vec::new();
    if let Some(root) = root {
        collect_chrome_tier_zero(root, scan, &[], &mut matches);
    }
    matches
}

fn collect_chrome_tier_zero(
    node: &ObservedSubtree,
    scan: &DeferredRowScan,
    path: &[usize],
    matches: &mut Vec<Vec<usize>>,
) {
    let role = node
        .evidence()
        .role
        .known()
        .map(String::as_str)
        .unwrap_or("");
    let name = node.evidence().name.known().map(String::as_str);
    let description = node.evidence().description.known().map(String::as_str);
    let value = node.evidence().value.known().map(String::as_str);
    let candidate = match &node.evidence().ref_evidence.available_actions {
        agent_desktop_core::LocatorField::Known(actions) => {
            ScanCandidate::for_role_actions(role, actions)
        }
        agent_desktop_core::LocatorField::Absent => ScanCandidate::for_role_actions(role, &[]),
        agent_desktop_core::LocatorField::Unknown => ScanCandidate::for_role(role),
    };
    if candidate.count_evidence_complete()
        && scan.admits(candidate)
        && scan.is_tier_zero(role, name, description, value)
    {
        matches.push(path.to_vec());
    }
    for (index, child) in node.children().iter().enumerate() {
        let mut child_path = path.to_vec();
        child_path.push(index);
        collect_chrome_tier_zero(child, scan, &child_path, matches);
    }
}

fn decisive_targets<'a>(
    targets: &'a [(Vec<usize>, usize, bool)],
    scan: &DeferredRowScan,
) -> Vec<&'a (Vec<usize>, usize, bool)> {
    let ranks = targets.iter().map(|(_, rank, _)| *rank).collect::<Vec<_>>();
    scan.decisive_match_indices(&ranks)
        .into_iter()
        .map(|index| &targets[index])
        .collect()
}

fn hydration_rows(
    targets: &[&(Vec<usize>, usize, bool)],
    scopes: &[Vec<usize>],
    scan: &DeferredRowScan,
) -> std::collections::BTreeSet<usize> {
    let mut rows: std::collections::BTreeSet<usize> = targets
        .iter()
        .map(|(path, _, _)| path)
        .chain(scopes.iter())
        .filter_map(|path| path.first().copied())
        .collect();
    if scan.reads_pure_text() {
        let matched = rows.iter().copied().collect::<Vec<_>>();
        for row in matched {
            if row > 0 {
                rows.insert(row - 1);
            }
        }
    }
    if scan.is_block_scan() {
        rows.insert(0);
    }
    rows
}

fn collect_matches(
    node: &ScanNode,
    scan: &DeferredRowScan,
    path: &[usize],
    targets: &mut Vec<(Vec<usize>, usize, bool)>,
    scopes: &mut Vec<Vec<usize>>,
) {
    let canonical = node
        .role
        .as_deref()
        .map(|role| crate::tree::roles::ax_role_and_subrole_to_str(role, node.subrole.as_deref()))
        .unwrap_or("");
    let candidate = ScanCandidate::for_role(canonical);
    let name = if agent_desktop_core::description_supplies_name(&node.evidence) {
        None
    } else {
        node.name.as_deref()
    };
    if let Some(rank) = scan.matches_candidate(
        candidate,
        canonical,
        name,
        node.evidence.description.as_deref(),
        node.value.as_deref(),
    ) {
        targets.push((path.to_vec(), rank, candidate.count_evidence_complete()));
    }
    if scan.matches_scope(name, node.value.as_deref()) && scopes.len() < 2 {
        scopes.push(path.to_vec());
    }
    for (index, child) in node.children.iter().enumerate() {
        let mut child_path = path.to_vec();
        child_path.push(index);
        collect_matches(child, scan, &child_path, targets, scopes);
    }
}

#[cfg(test)]
#[path = "deferred_scan_tests.rs"]
mod tests;
