use super::test_scan;
use crate::adapter::minimal_accessibility_node as node;
use crate::locator::live_locator::RowFilter;

fn static_text(text: &str) -> crate::AccessibilityNode {
    let mut label = node("statictext", "");
    label.identity.name = None;
    label.identity.value = Some(text.into());
    label
}

#[test]
fn static_row_text_is_not_a_name_locator_candidate() {
    let scan = test_scan("Run");
    let row = crate::adapter::test_support::observed_subtree(static_text("Run"));
    let assessment = RowFilter::new(&scan).assess(&row);
    assert!(assessment.target_matches.is_empty());
}

#[test]
fn a_control_with_the_same_text_is_a_name_locator_candidate() {
    let scan = test_scan("Run");
    let row = crate::adapter::test_support::observed_subtree(node("button", "Run"));
    let assessment = RowFilter::new(&scan).assess(&row);
    assert_eq!(assessment.target_matches.len(), 1);
    assert_eq!(assessment.target_matches[0].rank, 0);
}
