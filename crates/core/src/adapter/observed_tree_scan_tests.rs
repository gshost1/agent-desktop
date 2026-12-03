use super::{scan_summary, test_scan};
use crate::adapter::minimal_accessibility_node as node;

fn static_text(text: &str) -> crate::AccessibilityNode {
    let mut label = node("statictext", "");
    label.identity.name = None;
    label.identity.value = Some(text.into());
    label
}

#[test]
fn static_row_text_is_not_a_name_locator_candidate() {
    let scan = test_scan("Run");
    let summary = scan_summary(&static_text("Run"), &scan);
    assert_eq!(summary.0, 0);
    assert_eq!(summary.1, 0);
}

#[test]
fn a_control_with_the_same_text_is_a_name_locator_candidate() {
    let scan = test_scan("Run");
    let control = node("button", "Run");
    let summary = scan_summary(&control, &scan);
    assert_eq!(summary.0, 1);
    assert_eq!(summary.1, 1);
}
