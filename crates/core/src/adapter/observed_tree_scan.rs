#[cfg(test)]
use crate::EngineLocator;
use crate::locator::live_locator::{
    DeferredRowScan, DeferredScanOutcome, LocatorStats, ObservationSource, ObservedSubtree,
    ObservedTree,
};
use crate::{AccessibilityNode, AdapterError, ScanCandidate};
use std::sync::Arc;

pub(crate) fn observed_tree(
    root: &crate::locator::live_locator::ObservationRoot<'_>,
    node: AccessibilityNode,
    scan: Arc<DeferredRowScan>,
) -> Result<ObservedTree, AdapterError> {
    let mut stats = LocatorStats::default();
    let mut scan_seen = false;
    let scanned = scanned_subtree(node, &scan, &mut stats, &mut scan_seen);
    if scan_seen && stats.reads.locator_scan == DeferredScanOutcome::NotRequested {
        stats.reads.locator_scan = DeferredScanOutcome::Complete;
    }
    ObservedTree::from_roots(
        vec![scanned],
        ObservationSource::from_root(root, root.surface()),
        stats,
        true,
    )
}

fn scanned_subtree(
    node: AccessibilityNode,
    scan: &DeferredRowScan,
    stats: &mut LocatorStats,
    scan_seen: &mut bool,
) -> ObservedSubtree {
    if deferred_role(&node.role) {
        *scan_seen = true;
        return scan_deferred(node, scan, stats);
    }
    let truncated = node.subtree_truncated;
    let mut shell_source = node;
    let children_source = std::mem::take(&mut shell_source.children);
    let children = children_source
        .into_iter()
        .map(|child| scanned_subtree(child, scan, stats, scan_seen))
        .collect::<Vec<_>>();
    let complete = children.iter().all(ObservedSubtree::is_complete) && !truncated;
    let mut shell = super::test_support::observed_subtree(shell_source);
    shell.children = children;
    shell.completeness.subtree_complete = complete;
    shell
}

fn scan_deferred(
    node: AccessibilityNode,
    scan: &DeferredRowScan,
    stats: &mut LocatorStats,
) -> ObservedSubtree {
    let mut shell_source = node;
    let row_sources = std::mem::take(&mut shell_source.children);
    let total = row_sources.len();
    let mut rows = Vec::new();
    let mut target_index = 0_usize;
    let mut scope_index = 0_usize;
    let mut tier_zero = 0_usize;
    let mut complete = !shell_source.subtree_truncated;
    for (row_index, row) in row_sources.into_iter().enumerate() {
        let summary = scan_summary(&row, scan);
        complete &= !summary.3;
        tier_zero += summary.1;
        let needed = scan.match_cap();
        let first_target = target_index;
        target_index += summary.0;
        let first_scope = scope_index;
        scope_index += summary.2;
        let hydrate = (first_target < needed && summary.0 > 0)
            || (first_scope < 2 && summary.2 > 0)
            || (scan.is_block_scan() && row_index == 0);
        if hydrate {
            stats.traversal.nodes_visited += count_nodes(&row);
            rows.push(super::test_support::observed_subtree(row));
        }
    }
    if stats.reads.locator_scan == DeferredScanOutcome::NotRequested {
        stats.reads.locator_scan = if !complete {
            DeferredScanOutcome::Incomplete
        } else if !scan.scoped() && scan.nth().is_none() && tier_zero >= 2 {
            DeferredScanOutcome::AmbiguousEarlyExit
        } else {
            DeferredScanOutcome::Complete
        };
    } else if !complete {
        stats.reads.locator_scan = DeferredScanOutcome::Incomplete;
    }
    shell_source.subtree_truncated = false;
    shell_source.children_count = None;
    let mut shell = super::test_support::observed_subtree(shell_source);
    shell.children = rows;
    shell.completeness.subtree_complete = complete && shell.children.len() == total;
    shell.children_count = (shell.children.len() < total)
        .then(|| u32::try_from(total).ok())
        .flatten()
        .filter(|count| *count > 0);
    shell
}

fn scan_summary(node: &AccessibilityNode, scan: &DeferredRowScan) -> (usize, usize, usize, bool) {
    let candidate = ScanCandidate::for_role(&node.role);
    let scan_name = node.identity.name.as_deref().or_else(|| {
        (node.role == "statictext")
            .then_some(node.identity.value.as_deref())
            .flatten()
    });
    let rank = scan.matches_candidate(
        candidate,
        &node.role,
        scan_name,
        node.identity.value.as_deref(),
    );
    let target = rank.is_some() as usize;
    let tier_zero = (rank == Some(0)) as usize;
    let scope = scan.matches_scope(scan_name, node.identity.value.as_deref()) as usize;
    let incomplete = node.subtree_truncated
        || node
            .children_count
            .is_some_and(|count| count as usize != node.children.len());
    node.children.iter().fold(
        (target, tier_zero, scope, incomplete),
        |mut totals, child| {
            let child_summary = scan_summary(child, scan);
            totals.0 += child_summary.0;
            totals.1 += child_summary.1;
            totals.2 += child_summary.2;
            totals.3 |= child_summary.3;
            totals
        },
    )
}

fn count_nodes(node: &AccessibilityNode) -> u64 {
    1 + node.children.iter().map(count_nodes).sum::<u64>()
}

fn deferred_role(role: &str) -> bool {
    matches!(role, "list" | "table" | "outline" | "browser")
}

#[cfg(test)]
fn test_scan(name: &str) -> DeferredRowScan {
    DeferredRowScan::for_locator(&EngineLocator::Match {
        name: Some(name.into()),
        role: None,
        text: None,
        within: None,
        nth: None,
        after: None,
    })
    .map(|scan| (*scan).clone())
    .unwrap()
}

#[cfg(test)]
#[path = "observed_tree_scan_tests.rs"]
mod tests;
