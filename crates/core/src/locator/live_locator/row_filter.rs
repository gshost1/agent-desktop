use super::{
    DeferredRowScan, LocatorField, ObservedSubtree, RowAssessment, ScanCandidate, ScanMatch,
    admits_candidate, deferred_role_for_scan,
};
use crate::AccessibilityNode;
use crate::engine::legacy::scroll_target;
use crate::engine::legacy::{locator_description, name_match};
use crate::engine::model::{block_kind_for, node_text, projector, secret_text};
use crate::refs::ref_alloc::is_ref_able_role_actions;
use crate::tree::roles::is_interactive_role;

/// Conservative classifier shared by platform scans and test doubles. A row
/// is hydration-free only when every field resolution could consult is known
/// and proves no match; every uncertainty selects the row for a full read.
pub struct RowFilter<'a> {
    scan: &'a DeferredRowScan,
}

impl<'a> RowFilter<'a> {
    pub fn new(scan: &'a DeferredRowScan) -> Self {
        Self { scan }
    }

    pub fn assess(&self, row: &ObservedSubtree) -> RowAssessment {
        if !row.is_complete()
            || row
                .children_count
                .is_some_and(|count| count as usize != row.children().len())
        {
            return RowAssessment::incomplete();
        }
        let projected = projected_node(row);
        let safe = secret_text::without_secrets(&projected);
        let mut assessment = RowAssessment::complete();
        self.assess_pair(row, safe.as_ref(), &[], &mut assessment);
        assessment
    }

    fn assess_pair(
        &self,
        observed: &ObservedSubtree,
        node: &AccessibilityNode,
        path: &[usize],
        assessment: &mut RowAssessment,
    ) {
        if projector::is_scroll_bar(node) {
            return;
        }
        let unknown = self.unknown_consulted(observed);
        let actions_unknown = observed
            .evidence()
            .ref_evidence
            .available_actions
            .is_unknown()
            && !is_interactive_role(&node.role);
        if unknown || actions_unknown {
            if let Some(rank) = self.possible_rank(node, true) {
                assessment.target_matches.push(ScanMatch {
                    path: path.to_vec(),
                    rank,
                    definite: false,
                });
            }
            if self.scope_possible(node) {
                assessment.scope_matches.push(ScanMatch {
                    path: path.to_vec(),
                    rank: 0,
                    definite: false,
                });
            }
        } else {
            self.known_assessment(node, path, assessment);
        }
        for (index, (observed_child, child)) in observed
            .children()
            .iter()
            .zip(node.children.iter())
            .enumerate()
        {
            let mut child_path = path.to_vec();
            child_path.push(index);
            self.assess_pair(observed_child, child, &child_path, assessment);
        }
    }

    fn unknown_consulted(&self, observed: &ObservedSubtree) -> bool {
        let evidence = observed.evidence();
        if evidence.role.is_unknown() {
            return true;
        }
        let query = self.scan.query();
        (query.name.is_some() && evidence.name.is_unknown())
            || (query.name.is_some() && evidence.description.is_unknown())
            || (query.block_label.is_some() && evidence.name.is_unknown())
            || ((query.text.is_some() || !query.scope_texts.is_empty() || self.scan.is_search())
                && evidence.value.is_unknown())
            || (!query.scope_texts.is_empty() && evidence.name.is_unknown())
    }

    fn possible_rank(&self, node: &AccessibilityNode, uncertain: bool) -> Option<usize> {
        let candidate = if uncertain {
            ScanCandidate::for_role(&node.role)
        } else {
            ScanCandidate::for_role_actions(&node.role, &node.presentation.available_actions)
        };
        let query = self.scan.query();
        if self.scan.is_block_scan() {
            return self.block_rank(node);
        }
        if !admits_candidate(
            query.name.as_deref(),
            query.role.as_deref(),
            query.text.as_deref(),
            candidate,
        ) {
            return None;
        }
        match candidate {
            ScanCandidate::Control | ScanCandidate::PotentialControl => self.control_rank(node),
            ScanCandidate::Text => self.text_rank(node),
            ScanCandidate::Other => None,
        }
    }

    fn scope_possible(&self, node: &AccessibilityNode) -> bool {
        if self.scan.query().scope_texts.is_empty() {
            return false;
        }
        let control = self.scope_rank(
            node_text::control_name(node).as_str(),
            node_text::shown_value(node),
        );
        let own = self.scope_rank(
            node_text::own_label(node).unwrap_or_default(),
            node_text::shown_value(node),
        );
        let text = node_text::leaf_text(node).and_then(|text| self.scope_rank(&text, None));
        control.is_some() || own.is_some() || text.is_some()
    }

    fn known_assessment(
        &self,
        node: &AccessibilityNode,
        path: &[usize],
        assessment: &mut RowAssessment,
    ) {
        let actions = &node.presentation.available_actions;
        let interactive = is_interactive_role(&node.role);
        let control = interactive || is_ref_able_role_actions(&node.role, actions);
        let container =
            crate::engine::model::block_kind_for::is_interactive_container_role(&node.role);
        let definite_control = interactive && !container;
        if control {
            if let Some(rank) = self.control_rank(node) {
                assessment.target_matches.push(ScanMatch {
                    path: path.to_vec(),
                    rank,
                    definite: definite_control,
                });
            }
            if let Some(rank) = self.scope_rank(
                node_text::control_name(node).as_str(),
                node_text::shown_value(node),
            ) {
                assessment.scope_matches.push(ScanMatch {
                    path: path.to_vec(),
                    rank,
                    definite: definite_control,
                });
            }
            return;
        }
        if let Some(rank) = self.possible_rank(node, false) {
            assessment.target_matches.push(ScanMatch {
                path: path.to_vec(),
                rank,
                definite: true,
            });
        }
        if let Some(rank) = self.scope_rank(
            node_text::own_label(node).unwrap_or_default(),
            node_text::shown_value(node),
        ) {
            assessment.scope_matches.push(ScanMatch {
                path: path.to_vec(),
                rank,
                definite: true,
            });
        }
    }

    fn control_rank(&self, node: &AccessibilityNode) -> Option<usize> {
        if self.scan.is_block_scan() || !self.scan.role_matches(&node.role) {
            return None;
        }
        let query = self.scan.query();
        if let Some(text) = query.text.as_deref() {
            let folded = name_match::normalize(text);
            name_match::scope_rank(
                &node_text::control_name(node),
                node_text::shown_value(node),
                &folded,
            )?;
        }
        let supplies_name = locator_description::uses_fallback_name(node);
        let name = if supplies_name {
            String::new()
        } else {
            node_text::control_name(node)
        };
        let description = node.identity.description.as_deref();
        match query.name.as_deref() {
            Some(name_query) => {
                name_match::rank(&name, description, &name_match::normalize(name_query))
            }
            None => Some(0),
        }
    }

    fn text_rank(&self, node: &AccessibilityNode) -> Option<usize> {
        let query = self.scan.query();
        if self.scan.is_block_scan() || !query.pure_text() || !self.scan.role_matches(&node.role) {
            return None;
        }
        let text = node_text::leaf_text(node)?;
        let folded = name_match::normalize(query.text.as_deref()?);
        (name_match::scope_rank(&text, None, &folded).is_some()).then_some(0)
    }

    fn block_rank(&self, node: &AccessibilityNode) -> Option<usize> {
        let query = self.scan.query();
        let label = query.block_label.as_deref()?;
        let kind = block_kind_for::block_kind_for(&node.role);
        if !scroll_target::is_scrollable_block(&kind) {
            return None;
        }
        let actual = node_text::own_label(node)?;
        (name_match::normalize(actual) == name_match::normalize(label)).then_some(0)
    }

    fn scope_rank(&self, name: &str, value: Option<&str>) -> Option<usize> {
        self.scan
            .query()
            .scope_texts
            .iter()
            .filter_map(|text| {
                name_match::scope_rank(name, value, &name_match::normalize(text)).map(usize::from)
            })
            .min()
    }
}

pub const MAX_SCAN_HYDRATIONS: usize = 32;

/// Chooses rows for full hydration in document order. The boolean reports
/// whether the cap cut the selection, which makes the scan incomplete rather
/// than silently dropping evidence.
pub fn select_hydrations(
    scan: &DeferredRowScan,
    rows: &[RowAssessment],
) -> (std::collections::BTreeSet<usize>, bool) {
    let mut selected = std::collections::BTreeSet::new();
    if scan.mode == super::ScanMode::Enumerate {
        for (index, row) in rows.iter().enumerate() {
            if !row.complete || !row.target_matches.is_empty() || !row.scope_matches.is_empty() {
                selected.insert(index);
            }
        }
    } else if scan.is_block_scan() {
        if !rows.is_empty() {
            selected.insert(0);
        }
        for (index, row) in rows.iter().enumerate().skip(1) {
            if !row.complete || !row.target_matches.is_empty() || !row.scope_matches.is_empty() {
                selected.insert(index);
            }
        }
    } else {
        let best_definite = (!scan.scoped())
            .then(|| {
                rows.iter()
                    .flat_map(|row| row.target_matches.iter())
                    .filter(|found| found.definite)
                    .map(|found| found.rank)
                    .min()
            })
            .flatten();
        let mut retained_best = 0_usize;
        let keep_best = scan.nth.unwrap_or(2).max(1) as usize;
        for (index, row) in rows.iter().enumerate() {
            if !row.complete || !row.scope_matches.is_empty() {
                selected.insert(index);
                continue;
            }
            let mut retain_row = false;
            for found in &row.target_matches {
                let rank_ok = best_definite.is_none_or(|best| found.rank <= best);
                if !found.definite || (rank_ok && Some(found.rank) != best_definite) {
                    retain_row = true;
                } else if Some(found.rank) == best_definite && retained_best < keep_best {
                    retained_best += 1;
                    retain_row = true;
                }
            }
            if retain_row {
                selected.insert(index);
            }
        }
    }
    let capped = selected.len() > MAX_SCAN_HYDRATIONS;
    if capped {
        selected = selected.into_iter().take(MAX_SCAN_HYDRATIONS).collect();
    }
    (selected, capped)
}

/// Exact and weaker target matches already proven in chrome. Deferred list
/// roots stop the walk: their rows are evidence the scan itself must supply.
pub fn chrome_matches(
    root: &ObservedSubtree,
    scan: &DeferredRowScan,
) -> Vec<(Vec<usize>, usize, bool)> {
    RowFilter::new(scan)
        .assess(&chrome_fragment(root))
        .target_matches
        .into_iter()
        .map(|found| (found.path, found.rank, found.definite))
        .collect()
}

fn chrome_fragment(node: &ObservedSubtree) -> ObservedSubtree {
    let children = if !node.children().is_empty() && deferred_role_for_scan(node) {
        Vec::new()
    } else {
        node.children().iter().map(chrome_fragment).collect()
    };
    ObservedSubtree {
        evidence: node.evidence().clone(),
        children,
        completeness: node.completeness,
        children_count: node.children_count,
        source_child_index: node.source_child_index,
        wrapper: node.wrapper,
    }
}

fn field<T: Clone>(field: &LocatorField<T>) -> Option<T> {
    field.known().cloned()
}

fn projected_node(observed: &ObservedSubtree) -> AccessibilityNode {
    let evidence = observed.evidence();
    AccessibilityNode {
        ref_id: None,
        role: evidence
            .role
            .known()
            .cloned()
            .unwrap_or_else(|| "unknown".into()),
        identity: crate::NodeIdentity {
            retained_object: evidence.identifiers.retained_object().map(str::to_owned),
            name: field(&evidence.name).filter(|text| !text.is_empty()),
            value: field(&evidence.value).filter(|text| !text.is_empty()),
            description: field(&evidence.description).filter(|text| !text.is_empty()),
            native_id: evidence.identifiers.preferred_identifier().cloned(),
        },
        presentation: crate::NodePresentation {
            hint: None,
            states: evidence.states.known().cloned().unwrap_or_default(),
            available_actions: evidence
                .ref_evidence
                .available_actions
                .known()
                .cloned()
                .unwrap_or_default(),
            bounds: evidence.ref_evidence.bounds.known().copied(),
            ref_bounds: evidence.ref_evidence.window_bounds.known().copied(),
            descriptors: evidence.ref_evidence.descriptors.clone(),
            scrolls_vertically: evidence.ref_evidence.scrolls_vertically,
        },
        children_count: observed.children_count,
        subtree_truncated: !observed.is_complete(),
        children: observed.children().iter().map(projected_node).collect(),
    }
}

#[cfg(test)]
#[path = "row_filter_tests.rs"]
mod tests;
