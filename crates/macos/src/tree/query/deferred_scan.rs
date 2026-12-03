use super::{
    deferred_list::DeferredList,
    deferred_scan_read::{ScanContext, read_scan_subtree},
    traversal::LocatorTraversal,
};
use agent_desktop_core::{
    AdapterError, DeferredRowScan, DeferredScanOutcome, ObservedSubtree, RowFilter,
    select_hydrations,
};

impl LocatorTraversal {
    pub(super) fn scan_rows(
        &mut self,
        mut list: DeferredList,
        scan: &DeferredRowScan,
        chrome: &[(Vec<usize>, usize, bool)],
        chrome_complete: bool,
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
        let mut assessments = Vec::new();
        let mut complete = list.children.complete && !list.children.truncated();
        let mut scanned_rows = 0_usize;
        let elements = std::mem::take(&mut list.children.elements);
        let chrome_tier_zero = chrome
            .iter()
            .filter(|(_, rank, definite)| *rank == 0 && *definite)
            .count();
        let mut list_tier_zero = 0_usize;
        let mut early_ambiguity = false;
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
            let mut context = ScanContext {
                scan,
                deadline: self.deadline,
                usage: &mut self.usage,
                arena: &mut self.arena,
            };
            let scanned = read_scan_subtree(row, parent, &mut context);
            complete &= scanned.subtree.is_complete();
            let assessment = RowFilter::new(scan).assess(&scanned.subtree);
            list_tier_zero += assessment
                .target_matches
                .iter()
                .filter(|found| found.rank == 0 && found.definite)
                .count();
            assessments.push(assessment);
            scanned_rows += 1;
            if !scan.scoped() && scan.nth().is_none() && chrome_tier_zero + list_tier_zero >= 2 {
                early_ambiguity = true;
                break;
            }
            let _ = row_index;
        }
        let finished = scanned_rows == elements.len();
        complete &= finished || early_ambiguity;
        let scan_evidence_complete = complete;
        let (mut hydrate, capped) = if early_ambiguity {
            (
                assessments
                    .iter()
                    .enumerate()
                    .filter(|(_, row)| {
                        row.target_matches
                            .iter()
                            .any(|found| found.rank == 0 && found.definite)
                    })
                    .map(|(index, _)| index)
                    .take(2)
                    .collect(),
                false,
            )
        } else {
            select_hydrations(scan, &assessments)
        };
        if scan.reads_pure_text() {
            for index in hydrate.clone() {
                if index > 0 {
                    hydrate.insert(index - 1);
                }
            }
        }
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
        self.note_scan_outcome(
            scan_evidence_complete && hydration_complete && !capped && chrome_complete,
            false,
        );
        let omitted =
            children.len() < total_count || !list.children.complete || list.children.truncated();
        self.rows_unread |= omitted;
        let children_count = omitted
            .then(|| u32::try_from(total_count).ok())
            .flatten()
            .filter(|count| *count > 0);
        Ok((children, complete && !omitted, children_count))
    }

    pub(super) fn note_scan_outcome(&mut self, complete: bool, _ambiguous: bool) {
        let outcome = if complete {
            DeferredScanOutcome::Complete
        } else {
            DeferredScanOutcome::Incomplete
        };
        self.arena.stats.reads.locator_scan = match self.arena.stats.reads.locator_scan {
            DeferredScanOutcome::Incomplete => DeferredScanOutcome::Incomplete,
            _ => outcome,
        };
    }
}

#[cfg(test)]
#[path = "deferred_scan_tests.rs"]
mod tests;
