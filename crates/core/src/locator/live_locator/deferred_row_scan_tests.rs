use super::{DeferredRowScan, ScanMode, ScanQuery};

fn scan_for(name: &str, nth: Option<u32>) -> DeferredRowScan {
    DeferredRowScan {
        query: ScanQuery {
            name: Some(name.into()),
            ..ScanQuery::default()
        },
        mode: ScanMode::Unique,
        nth,
        within_token: None,
        scoped: false,
    }
}

#[test]
fn scan_matching_uses_engine_normalization_and_tiers() {
    use crate::engine::legacy::name_match::{normalize, rank, scope_rank};
    assert_eq!(normalize("  Save   As: "), "save as");
    assert_eq!(rank("Save", None, "save"), Some(0));
    assert_eq!(rank("Save As", None, "save"), Some(2));
    assert_eq!(rank("please save now", None, "save"), Some(3));
    assert_eq!(scope_rank("before", Some("after"), "after"), Some(1));
}

#[test]
fn rows_impossible_only_for_menuitem_role() {
    let mut scan = scan_for("Export", None);
    scan.query.role = Some("menuitem".into());
    assert!(scan.rows_impossible());
    scan.query.role = Some("button".into());
    assert!(!scan.rows_impossible());
}

#[test]
fn two_definite_chrome_tier_zero_matches_skip_every_unscoped_list() {
    let scan = scan_for("Save", None);
    let matches = vec![(vec![0], 0, true), (vec![2], 0, true)];
    assert!(scan.skips_list(&[3], &matches));
}

#[test]
fn nth_tier0_before_deferred_list_skips_later_tables() {
    let scan = scan_for("E2E Choice", Some(2));
    let matches = vec![(vec![0, 1], 0, true), (vec![0, 3], 0, true)];
    assert!(scan.skips_list(&[1], &matches));
    assert!(!scan.skips_list(&[0, 2], &matches));
}

#[test]
fn scoped_locators_never_skip_lists_on_match_counts_or_positions() {
    let mut scan = scan_for("Save", None);
    scan.query.scope_texts.push("Scope".into());
    let matches = vec![(vec![0], 0, true), (vec![2], 0, true)];
    assert!(!scan.skips_list(&[3], &matches));
    scan.nth = Some(2);
    assert!(!scan.skips_list(&[3], &matches));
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
        scan.query.role = Some(contract.into());
        assert!(
            scan.role_matches(platform),
            "{platform} must match {contract}"
        );
    }
}

#[test]
fn search_scans_need_values_and_enumerate() {
    let scan = DeferredRowScan::for_search("Save", None);
    assert!(scan.needs_value());
    assert_eq!(scan.mode(), ScanMode::Enumerate);
}

#[test]
fn id_anchors_make_a_locator_scoped_even_without_scope_text() {
    for anchor in [
        Some(crate::Anchor::Id {
            id: crate::NodeId(9),
        }),
        None,
    ] {
        let locator = crate::EngineLocator::Match {
            name: Some("Run".into()),
            role: None,
            text: None,
            within: anchor.clone(),
            nth: None,
            after: if anchor.is_none() {
                Some(crate::Anchor::Id {
                    id: crate::NodeId(9),
                })
            } else {
                None
            },
        };
        let scan = DeferredRowScan::for_locator(&locator).unwrap();
        assert!(scan.scoped());
        let matches = vec![(vec![0], 0, true), (vec![1], 0, true)];
        assert!(!scan.skips_list(&[2], &matches));
    }
}
