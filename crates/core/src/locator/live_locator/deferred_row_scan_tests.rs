use super::{DeferredRowScan, normalize, rank, scope_rank};

fn scan_for(name: &str, nth: Option<u32>) -> DeferredRowScan {
    DeferredRowScan {
        role: None,
        name: Some(name.into()),
        text: None,
        block_label: None,
        scope_texts: Vec::new(),
        within_path: None,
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
    assert!(scan.is_tier_zero("button", Some("Save"), None));
    assert!(!scan.is_tier_zero("button", Some("Save As"), None));
    assert_eq!(scan.matches_target("link", Some("Save"), None), Some(0));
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
fn disjoint_within_path_skips_but_containing_paths_do_not() {
    let mut scan = scan_for("Save", None);
    scan.within_path = Some(vec![0, 2]);
    assert!(scan.outside_scope(&[1, 0]));
    assert!(scan.outside_scope(&[0, 3]));
    assert!(!scan.outside_scope(&[0, 2, 4]));
    assert!(!scan.outside_scope(&[0]));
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
    assert!(!scan.skips_list(&[0, 2], &matches));
}

#[test]
fn matches_needed_is_two_for_uniqueness_and_nth_for_indexed_choice() {
    assert_eq!(scan_for("Save", None).matches_needed(), 2);
    assert_eq!(scan_for("Save", Some(4)).matches_needed(), 4);
}
