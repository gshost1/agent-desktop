use super::{DeferredRowScan, normalize, rank, scope_rank};

fn scan_for(name: &str, nth: Option<u32>) -> DeferredRowScan {
    DeferredRowScan {
        role: None,
        name: Some(name.into()),
        text: None,
        block_label: None,
        scope_texts: Vec::new(),
        scoped: false,
        nth,
    }
}

#[test]
fn scan_matching_uses_engine_normalization_and_tiers() {
    assert_eq!(normalize("  Save   As: "), "save as");
    assert_eq!(rank("Save", None, "save"), Some(0));
    assert_eq!(rank("Save As", None, "save"), Some(2));
    assert_eq!(rank("please save now", None, "save"), Some(3));
    assert_eq!(scope_rank("before", Some("after"), "after"), Some(1));

    let scan = scan_for("Save", None);
    assert!(scan.is_tier_zero("button", Some("Save"), None, None));
    assert!(!scan.is_tier_zero("button", Some("Save As"), None, None));
    assert_eq!(
        scan.matches_target("link", Some("Save"), None, None),
        Some(0)
    );
}

#[test]
fn rows_impossible_only_for_menuitem_role() {
    let mut scan = scan_for("Export", None);
    scan.role = Some("menuitem".into());
    assert!(scan.rows_impossible());
    scan.role = Some("button".into());
    assert!(!scan.rows_impossible());
}

#[test]
fn two_chrome_tier_zero_matches_skip_every_deferred_list_without_nth() {
    let scan = scan_for("Save", None);
    let matches = vec![vec![0], vec![2]];
    assert!(scan.skips_list(&[3], &matches));
    let indexed = scan_for("Save", Some(2));
    assert!(indexed.skips_list(&[3], &matches));
}

#[test]
fn nth_tier0_before_deferred_list_skips_later_tables() {
    let scan = scan_for("E2E Choice", Some(2));
    let matches = vec![vec![0, 1], vec![0, 3]];
    assert!(scan.skips_list(&[1], &matches));
    assert_eq!(
        scan.skipped_list_outcome(&[1], &matches),
        Some(crate::DeferredScanOutcome::Complete)
    );
    assert!(!scan.skips_list(&[0, 2], &matches));
    assert_eq!(scan.skipped_list_outcome(&[0, 2], &matches), None);
}

#[test]
fn matches_needed_is_two_for_uniqueness_and_nth_for_indexed_choice() {
    assert_eq!(scan_for("Save", None).matches_needed(), 2);
    assert_eq!(scan_for("Save", Some(4)).matches_needed(), 4);
}

#[test]
fn platform_roles_are_compared_in_the_contract_role_vocabulary() {
    for (platform, contract) in [
        ("textfield", "textbox"),
        ("radiobutton", "radio"),
        ("combobox", "select"),
        ("incrementor", "stepper"),
    ] {
        let mut scan = scan_for("Save", None);
        scan.role = Some(contract.into());
        assert!(
            scan.is_tier_zero(platform, Some("Save"), None, None),
            "{platform} must match {contract}"
        );
    }
}

#[test]
fn scoped_locators_never_skip_lists_on_match_counts_or_positions() {
    let mut scan = scan_for("Save", None);
    scan.scoped = true;
    let matches = vec![vec![0], vec![2]];
    assert!(!scan.skips_list(&[3], &matches));
    scan.nth = Some(2);
    assert!(!scan.skips_list(&[3], &matches));
}

#[test]
fn scoped_locators_retain_every_match_but_unscoped_locators_stop_at_the_proof() {
    let mut scan = scan_for("Save", None);
    assert_eq!(scan.match_cap(), 2);
    scan.scoped = true;
    assert_eq!(scan.match_cap(), usize::MAX);
}

#[test]
fn scoped_locators_retain_weak_matches_until_containment_is_known() {
    let mut scan = scan_for("Save", None);
    scan.scoped = true;

    assert_eq!(scan.decisive_match_indices(&[2, 0, 3]), vec![0, 1, 2]);
}

#[test]
fn weak_matches_before_an_exact_match_do_not_fill_the_retention_cap() {
    let scan = scan_for("Save", None);
    assert_eq!(scan.decisive_match_indices(&[2, 3, 0, 0]), vec![2, 3]);
    assert_eq!(scan.decisive_match_indices(&[2, 3, 1]), vec![2]);
}

#[test]
fn scan_values_wait_for_positive_nonsecure_role_evidence() {
    use super::scan_value_permitted;
    assert!(scan_value_permitted(Some("AXTextField"), None, true, true));
    assert!(scan_value_permitted(
        Some("AXStaticText"),
        Some("AXCompactSubrole"),
        true,
        true
    ));
    for role_in_error in [None, Some("AXSecureTextField")] {
        assert!(!scan_value_permitted(role_in_error, None, true, true));
    }
    assert!(!scan_value_permitted(
        Some("AXTextField"),
        Some("AXSecureTextField"),
        true,
        true
    ));
    assert!(!scan_value_permitted(
        Some("AXTextField"),
        None,
        false,
        true
    ));
    assert!(!scan_value_permitted(
        Some("AXTextField"),
        None,
        true,
        false
    ));
}

#[test]
fn scan_child_labels_fail_closed_when_overflow_content_can_change_them() {
    use super::scan_child_label_result;
    assert_eq!(
        scan_child_label_result(vec!["one".into(), "one".into(), "two".into()], false),
        (Some("one two".into()), true)
    );
    assert_eq!(
        scan_child_label_result(vec!["one".into()], true),
        (Some("one".into()), false)
    );
}

#[test]
fn scan_ranking_uses_the_same_description_evidence_as_locate() {
    let scan = scan_for("Save draft", None);

    let description = scan
        .matches_target("button", Some("Save"), Some("Save draft"), None)
        .unwrap();
    let weak_name = scan
        .matches_target("button", Some("Save draft now"), None, None)
        .unwrap();
    assert_eq!(description, 1);
    assert_eq!(weak_name, 2);
    assert!(description < weak_name);
}
