use super::{MAX_SCAN_HYDRATIONS, RowFilter, select_hydrations};
use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::name_match;
use crate::engine::model::node_text;
use crate::locator::live_locator::{
    DeferredRowScan, RowAssessment, ScanCandidate, ScanMatch, ScanMode, ScanQuery, admits_candidate,
};

fn scan(query: ScanQuery) -> DeferredRowScan {
    DeferredRowScan {
        query,
        mode: ScanMode::Unique,
        nth: None,
        within_token: None,
        scoped: false,
    }
}

fn name_scan(name: &str) -> DeferredRowScan {
    scan(ScanQuery {
        name: Some(name.into()),
        ..ScanQuery::default()
    })
}

fn observed_test_subtree(node: crate::AccessibilityNode) -> super::ObservedSubtree {
    use crate::locator::live_locator::{
        IdentifierEvidence, LocatorEvidence, LocatorField, LocatorRefEvidence, ObservedSubtree,
    };
    fn field(value: Option<String>) -> LocatorField<String> {
        value
            .map(LocatorField::Known)
            .unwrap_or(LocatorField::Absent)
    }
    let evidence = LocatorEvidence {
        role: LocatorField::Known(node.role),
        name: field(node.identity.name),
        description: field(node.identity.description),
        value: field(node.identity.value),
        identifiers: IdentifierEvidence::typed(node.identity.native_id, Some(0), true),
        states: LocatorField::Known(node.presentation.states),
        ref_evidence: LocatorRefEvidence {
            scrolls_vertically: None,
            window_bounds: LocatorField::Absent,
            bounds: LocatorField::Absent,
            available_actions: LocatorField::Known(node.presentation.available_actions),
            descriptors: node.presentation.descriptors,
        },
    };
    let children = node
        .children
        .into_iter()
        .map(observed_test_subtree)
        .collect();
    ObservedSubtree::new(
        evidence,
        children,
        !node.subtree_truncated,
        node.children_count,
    )
}

fn uncertain_tree(node: crate::AccessibilityNode) -> super::ObservedSubtree {
    let mut tree = observed_test_subtree(node);
    mark_actions_unknown(&mut tree);
    tree
}

fn mark_actions_unknown(node: &mut super::ObservedSubtree) {
    node.evidence.ref_evidence.available_actions = crate::LocatorField::Unknown;
    for child in &mut node.children {
        mark_actions_unknown(child);
    }
}

fn assessment(scan: &DeferredRowScan, node: crate::AccessibilityNode) -> RowAssessment {
    RowFilter::new(scan).assess(&uncertain_tree(node))
}

#[test]
fn uncertain_nonmatching_structure_is_not_a_target_candidate() {
    let scan = name_scan("Run");
    let assessment = assessment(&scan, node("group", "Other"));
    assert!(assessment.target_matches.is_empty());
    let (selected, capped) = select_hydrations(&scan, &[assessment]);
    assert!(selected.is_empty());
    assert!(!capped);
}

#[test]
fn uncertain_matching_structure_can_be_a_control_and_is_hydrated() {
    let scan = name_scan("Run");
    let assessment = assessment(&scan, node("group", "Run"));
    assert_eq!(assessment.target_matches.len(), 1);
    assert!(!assessment.target_matches[0].definite);
    let (selected, capped) = select_hydrations(&scan, &[assessment]);
    assert_eq!(selected.len(), 1);
    assert!(!capped);
}

#[test]
fn a_potential_container_with_a_matching_block_label_is_hydrated() {
    let scan = scan(ScanQuery {
        block_label: Some("Files".into()),
        ..ScanQuery::default()
    });
    let assessment = assessment(&scan, node("table", "Files"));
    assert_eq!(assessment.target_matches.len(), 1);
    let (selected, _) = select_hydrations(&scan, &[assessment]);
    assert_eq!(selected.len(), 1);
}

#[test]
fn one_possible_match_in_160_rows_selects_only_that_row() {
    let scan = name_scan("Run");
    let rows = (0..160)
        .map(|index| {
            let name = if index == 87 { "Run" } else { "Other" };
            assessment(&scan, node("group", name))
        })
        .collect::<Vec<_>>();
    let (selected, capped) = select_hydrations(&scan, &rows);
    assert_eq!(selected.iter().copied().collect::<Vec<_>>(), vec![87]);
    assert!(!capped);
}

#[test]
fn hydration_cap_is_reported_instead_of_dropping_evidence() {
    let scan = name_scan("Run");
    let rows = (0..=MAX_SCAN_HYDRATIONS)
        .map(|_| RowAssessment {
            target_matches: vec![ScanMatch {
                path: vec![0],
                rank: 0,
                definite: false,
            }],
            scope_matches: Vec::new(),
            complete: true,
        })
        .collect::<Vec<_>>();
    let (selected, capped) = select_hydrations(&scan, &rows);
    assert_eq!(selected.len(), MAX_SCAN_HYDRATIONS);
    assert!(capped);
}

#[test]
fn enumeration_selects_every_uncertain_target_or_scope_row() {
    let scan = DeferredRowScan {
        query: ScanQuery {
            text: Some("Run".into()),
            scope_texts: vec!["Scope".into()],
            ..ScanQuery::default()
        },
        mode: ScanMode::Enumerate,
        nth: None,
        within_token: None,
        scoped: false,
    };
    let mut target = RowAssessment::complete();
    target.target_matches.push(ScanMatch {
        path: vec![0],
        rank: 0,
        definite: true,
    });
    let mut scope = RowAssessment::complete();
    scope.scope_matches.push(ScanMatch {
        path: vec![1],
        rank: 0,
        definite: true,
    });
    let rows = [
        RowAssessment::complete(),
        target,
        scope,
        RowAssessment::incomplete(),
    ];
    let (selected, _) = select_hydrations(&scan, &rows);
    assert_eq!(selected.iter().copied().collect::<Vec<_>>(), vec![1, 2, 3]);
}

fn oracle(scan: &DeferredRowScan, node: &crate::AccessibilityNode, uncertain: bool) -> bool {
    let candidate = if uncertain {
        ScanCandidate::for_role(&node.role)
    } else {
        ScanCandidate::for_role_actions(&node.role, &node.presentation.available_actions)
    };
    let query = scan.query();
    if !admits_candidate(
        query.name.as_deref(),
        query.role.as_deref(),
        query.text.as_deref(),
        candidate,
    ) {
        return false;
    }
    if !scan.role_matches(&node.role) {
        return false;
    }
    match candidate {
        ScanCandidate::Control | ScanCandidate::PotentialControl => {
            if let Some(text) = query.text.as_deref() {
                return name_match::scope_rank(
                    &node_text::control_name(node),
                    node_text::shown_value(node),
                    &name_match::normalize(text),
                )
                .is_some();
            }
            query.name.as_deref().is_none_or(|name| {
                name_match::rank(
                    &node_text::control_name(node),
                    node.identity.description.as_deref(),
                    &name_match::normalize(name),
                )
                .is_some()
            })
        }
        ScanCandidate::Text => query.text.as_deref().is_some_and(|text| {
            node_text::leaf_text(node).is_some_and(|leaf| {
                name_match::scope_rank(&leaf, None, &name_match::normalize(text)).is_some()
            })
        }),
        ScanCandidate::Other => false,
    }
}

#[test]
fn scan_equivalence_property_drift_guard() {
    let mut seed = 0x5eed_u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for case in 0..192 {
        let role = ["button", "group", "statictext", "image"][(next() % 4) as usize];
        let name = ["Run", "Run command", "Other", ""][(next() % 4) as usize];
        let value = ["Run", "Other", ""][(next() % 3) as usize];
        let unknown_actions = next() % 2 == 0;
        let pure_text = next() % 3 == 0;
        let mut item = node(role, name);
        item.identity.value = (!value.is_empty()).then(|| value.into());
        if !unknown_actions && next() % 3 == 0 {
            item.presentation.available_actions = vec![crate::actions::capability::CLICK.into()];
        }
        let scan = if pure_text {
            scan(ScanQuery {
                text: Some("Run".into()),
                ..ScanQuery::default()
            })
        } else {
            name_scan("Run")
        };
        let tree = if unknown_actions {
            uncertain_tree(item.clone())
        } else {
            observed_test_subtree(item.clone())
        };
        let got = !RowFilter::new(&scan)
            .assess(&tree)
            .target_matches
            .is_empty();
        let want = oracle(&scan, &item, unknown_actions);
        assert_eq!(
            got, want,
            "case {case}: role={role} name={name:?} value={value:?} unknown={unknown_actions} pure_text={pure_text}"
        );
    }
}
