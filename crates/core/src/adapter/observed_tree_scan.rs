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
    let mut chrome_tier0 = Vec::new();
    collect_chrome_tier_zero(&node, &scan, &[], &mut chrome_tier0);
    let scanned = scanned_subtree(node, &scan, &mut stats, &mut scan_seen, &[], &chrome_tier0);
    if stats.reads.locator_scan == DeferredScanOutcome::NotRequested {
        stats.reads.locator_scan = if scanned.is_complete() {
            DeferredScanOutcome::Complete
        } else {
            DeferredScanOutcome::Incomplete
        };
    }
    let rows_unread = has_unread_rows(&scanned);
    let mut tree = ObservedTree::from_roots(
        vec![scanned],
        ObservationSource::from_root(root, root.surface()),
        stats,
        true,
    )?;
    if rows_unread {
        tree.mark_rows_unread();
    }
    Ok(tree)
}

fn has_unread_rows(node: &ObservedSubtree) -> bool {
    node.children_count
        .is_some_and(|count| usize::try_from(count).unwrap_or(usize::MAX) > node.children().len())
        || node.children().iter().any(has_unread_rows)
}

fn scanned_subtree(
    node: AccessibilityNode,
    scan: &DeferredRowScan,
    stats: &mut LocatorStats,
    scan_seen: &mut bool,
    path: &[usize],
    chrome_tier0: &[Vec<usize>],
) -> ObservedSubtree {
    if deferred_role(&node.role) {
        *scan_seen = true;
        return scan_deferred(node, scan, stats, path, chrome_tier0);
    }
    let truncated = node.subtree_truncated;
    let mut shell_source = node;
    let children_source = std::mem::take(&mut shell_source.children);
    let children = children_source
        .into_iter()
        .enumerate()
        .map(|(index, child)| {
            let mut child_path = path.to_vec();
            child_path.push(index);
            scanned_subtree(child, scan, stats, scan_seen, &child_path, chrome_tier0)
        })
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
    path: &[usize],
    chrome_tier0: &[Vec<usize>],
) -> ObservedSubtree {
    let mut shell_source = node;
    let row_sources = std::mem::take(&mut shell_source.children);
    let total = row_sources.len();
    let skipped = scan.skipped_list_outcome(path, chrome_tier0).is_some();
    let structural_rows = scan.reads_pure_text().then(|| row_sources.clone());
    let mut hydrated_rows = std::collections::BTreeSet::new();
    let mut rows = Vec::new();
    let mut target_index = 0_usize;
    let mut scope_index = 0_usize;
    let mut tier_zero = 0_usize;
    let mut complete = !shell_source.subtree_truncated;
    let mut early_exit = false;
    for (row_index, row) in row_sources.into_iter().enumerate() {
        if skipped || early_exit {
            continue;
        }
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
        let hydration_failed = row.presentation.hint.as_deref() == Some("scan-hydration-failure");
        if hydrate && !hydration_failed {
            if scan.reads_pure_text() && row_index > 0 && hydrated_rows.insert(row_index - 1) {
                if let Some(source) = structural_rows
                    .as_ref()
                    .and_then(|rows| rows.get(row_index - 1))
                {
                    stats.traversal.nodes_visited += count_nodes(source);
                    rows.push(super::test_support::observed_subtree(source.clone()));
                }
            }
            if hydrated_rows.insert(row_index) {
                stats.traversal.nodes_visited += count_nodes(&row);
                rows.push(super::test_support::observed_subtree(row));
            }
        }
        complete &= !hydration_failed || early_exit;
        early_exit = !scan.scoped() && scan.nth().is_none() && tier_zero >= 2;
    }
    if skipped && stats.reads.locator_scan == DeferredScanOutcome::NotRequested {
        stats.reads.locator_scan = DeferredScanOutcome::Complete;
    } else if skipped {
    } else if stats.reads.locator_scan == DeferredScanOutcome::NotRequested {
        stats.reads.locator_scan = if !scan.scoped() && scan.nth().is_none() && tier_zero >= 2 {
            DeferredScanOutcome::AmbiguousEarlyExit
        } else if !complete {
            DeferredScanOutcome::Incomplete
        } else {
            DeferredScanOutcome::Complete
        };
    } else if stats.reads.locator_scan != DeferredScanOutcome::AmbiguousEarlyExit && !complete {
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

fn scan_name(node: &AccessibilityNode) -> Option<&str> {
    node.identity.name.as_deref().or_else(|| {
        (node.role == "statictext")
            .then_some(node.identity.value.as_deref())
            .flatten()
    })
}

fn scan_match_name(node: &AccessibilityNode) -> Option<&str> {
    let fallback = node.identity.description.as_deref().is_some_and(|text| {
        !text.trim().is_empty()
            && node
                .identity
                .name
                .as_deref()
                .is_none_or(|name| name.trim().is_empty())
    });
    if fallback { None } else { scan_name(node) }
}

fn collect_chrome_tier_zero(
    node: &AccessibilityNode,
    scan: &DeferredRowScan,
    path: &[usize],
    matches: &mut Vec<Vec<usize>>,
) {
    if deferred_role(&node.role) {
        return;
    }
    let candidate =
        ScanCandidate::for_role_actions(&node.role, &node.presentation.available_actions);
    if scan.admits(candidate)
        && scan.is_tier_zero(
            &node.role,
            scan_match_name(node),
            node.identity.description.as_deref(),
            node.identity.value.as_deref(),
        )
    {
        matches.push(path.to_vec());
    }
    for (index, child) in node.children.iter().enumerate() {
        let mut child_path = path.to_vec();
        child_path.push(index);
        collect_chrome_tier_zero(child, scan, &child_path, matches);
    }
}

fn scan_summary(node: &AccessibilityNode, scan: &DeferredRowScan) -> (usize, usize, usize, bool) {
    let candidate =
        ScanCandidate::for_role_actions(&node.role, &node.presentation.available_actions);
    let scan_name = scan_name(node);
    let match_name = scan_match_name(node);
    let rank = scan.matches_candidate(
        candidate,
        &node.role,
        match_name,
        node.identity.description.as_deref(),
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
