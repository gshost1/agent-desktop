use super::ancestor_path_contains;

#[test]
fn a_cycle_is_detected_only_on_the_current_ancestor_path() {
    assert!(ancestor_path_contains([10, 20], 20));
    assert!(!ancestor_path_contains([10, 20], 30));
    assert!(!ancestor_path_contains([10], 20));
}
