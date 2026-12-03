#[cfg(test)]
use crate::EngineLocator;
use crate::locator::live_locator::{
    DeferredRowScan, DeferredScanOutcome, LocatorStats, ObservationSource, ObservedSubtree,
    ObservedTree, RowFilter, chrome_matches, select_hydrations,
};
use std::sync::Arc;

pub(crate) fn observed_tree(
    root: &crate::locator::live_locator::ObservationRoot<'_>,
    node: crate::AccessibilityNode,
    scan: Arc<DeferredRowScan>,
) -> Result<ObservedTree, crate::AdapterError> {
    let mut stats = LocatorStats::default();
    let chrome = chrome_matches(&super::test_support::observed_subtree(node.clone()), &scan);
    let chrome_complete = chrome_complete(&node);
    let scanned = scan_node(node, &scan, &mut stats, &[], &chrome);
    if !chrome_complete {
        stats.reads.locator_scan = DeferredScanOutcome::Incomplete;
    }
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

fn chrome_complete(node: &crate::AccessibilityNode) -> bool {
    if deferred_role(&node.role) {
        return !node.subtree_truncated;
    }
    !node.subtree_truncated && node.children.iter().all(chrome_complete)
}

fn scan_node(
    node: crate::AccessibilityNode,
    scan: &DeferredRowScan,
    stats: &mut LocatorStats,
    path: &[usize],
    chrome: &[(Vec<usize>, usize, bool)],
) -> ObservedSubtree {
    if deferred_role(&node.role) {
        return scan_deferred(node, scan, stats, path, chrome);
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
            scan_node(child, scan, stats, &child_path, chrome)
        })
        .collect::<Vec<_>>();
    let complete = children.iter().all(ObservedSubtree::is_complete) && !truncated;
    let mut shell = super::test_support::observed_subtree(shell_source);
    shell.children = children;
    shell.completeness.subtree_complete = complete;
    shell
}

fn scan_deferred(
    node: crate::AccessibilityNode,
    scan: &DeferredRowScan,
    stats: &mut LocatorStats,
    path: &[usize],
    chrome: &[(Vec<usize>, usize, bool)],
) -> ObservedSubtree {
    let mut shell_source = node;
    let rows_source = std::mem::take(&mut shell_source.children);
    let total = rows_source.len();
    let filter = RowFilter::new(scan);
    let rows = rows_source
        .iter()
        .map(|row| filter.assess(&super::test_support::observed_subtree(row.clone())))
        .collect::<Vec<_>>();
    let skipped = scan.skips_list(path, chrome);
    let (mut hydrate, capped) = if skipped {
        (std::collections::BTreeSet::new(), false)
    } else {
        select_hydrations(scan, &rows)
    };
    if scan.reads_pure_text() {
        for index in hydrate.clone() {
            if index > 0
                && rows_source.get(index - 1).is_some_and(|row| {
                    matches!(row.role.as_str(), "disclosure" | "row" | "unknown")
                })
            {
                hydrate.insert(index - 1);
            }
        }
    }
    let source_complete = shell_source
        .children_count
        .is_none_or(|count| count as usize == total);
    let complete = skipped
        || (source_complete
            && rows.iter().all(|row| row.complete)
            && !capped
            && rows_source.iter().all(|row| {
                !row.subtree_truncated
                    && row
                        .children_count
                        .is_none_or(|count| count as usize == row.children.len())
            }));
    let mut children = Vec::new();
    if !skipped {
        for (index, row) in rows_source.into_iter().enumerate() {
            if hydrate.contains(&index) {
                stats.traversal.nodes_visited += count_nodes(&row);
                children.push(super::test_support::observed_subtree(row));
            }
        }
    }
    if stats.reads.locator_scan == DeferredScanOutcome::NotRequested {
        stats.reads.locator_scan = if complete {
            DeferredScanOutcome::Complete
        } else {
            DeferredScanOutcome::Incomplete
        };
    } else if !complete {
        stats.reads.locator_scan = DeferredScanOutcome::Incomplete;
    }
    shell_source.subtree_truncated = false;
    shell_source.children_count = None;
    let mut shell = super::test_support::observed_subtree(shell_source);
    shell.children = children;
    shell.completeness.subtree_complete = complete && shell.children.len() == total;
    shell.children_count = (shell.children.len() < total)
        .then(|| u32::try_from(total).ok())
        .flatten()
        .filter(|count| *count > 0);
    shell
}

fn count_nodes(node: &crate::AccessibilityNode) -> u64 {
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
