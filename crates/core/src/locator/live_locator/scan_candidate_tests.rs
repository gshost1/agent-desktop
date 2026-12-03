use super::{ScanCandidate, admits_candidate, column_children_duplicate};

#[test]
fn controls_are_candidates_for_name_role_and_text_locators() {
    assert!(admits_candidate(
        Some("Save"),
        None,
        None,
        ScanCandidate::Control
    ));
    assert!(admits_candidate(
        None,
        Some("button"),
        None,
        ScanCandidate::Control
    ));
    assert!(admits_candidate(
        None,
        None,
        Some("Save"),
        ScanCandidate::Control
    ));
}

#[test]
fn text_items_are_candidates_only_for_pure_text_locators() {
    assert!(admits_candidate(
        None,
        None,
        Some("Save"),
        ScanCandidate::Text
    ));
    assert!(!admits_candidate(
        Some("Save"),
        None,
        None,
        ScanCandidate::Text
    ));
    assert!(!admits_candidate(
        None,
        Some("button"),
        None,
        ScanCandidate::Text
    ));
    assert!(!admits_candidate(None, None, None, ScanCandidate::Other));
}

#[test]
fn scan_roles_split_controls_text_and_containers() {
    assert_eq!(ScanCandidate::for_role("button"), ScanCandidate::Control);
    assert_eq!(ScanCandidate::for_role("cell"), ScanCandidate::Control);
    assert_eq!(ScanCandidate::for_role("statictext"), ScanCandidate::Text);
    assert_eq!(
        ScanCandidate::for_role("group"),
        ScanCandidate::PotentialControl
    );
    assert_eq!(
        ScanCandidate::for_role("table"),
        ScanCandidate::PotentialControl
    );
}

#[test]
fn table_columns_duplicate_rows_but_browser_columns_are_content() {
    assert!(column_children_duplicate(Some("table")));
    assert!(column_children_duplicate(Some("outline")));
    assert!(!column_children_duplicate(Some("browser")));
    assert!(!column_children_duplicate(None));
}

#[test]
fn action_evidence_uses_the_ref_projection_rule() {
    let click = || vec![crate::actions::capability::CLICK.to_owned()];
    assert_eq!(
        ScanCandidate::for_role_actions("group", &click()),
        ScanCandidate::Control
    );
    assert_eq!(
        ScanCandidate::for_role_actions("group", &[]),
        ScanCandidate::Other
    );
    assert_eq!(
        ScanCandidate::for_role_actions("button", &[]),
        ScanCandidate::Control
    );
}
