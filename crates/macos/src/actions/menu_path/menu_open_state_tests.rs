use super::{MenuOpenState, evidence};

#[test]
fn a_selected_menu_bar_item_is_open_and_a_deselected_one_is_closed() {
    assert_eq!(
        evidence(true, Some(true), None, None, None),
        MenuOpenState::Open
    );
    assert_eq!(
        evidence(true, Some(false), None, None, None),
        MenuOpenState::Closed
    );
}

#[test]
fn a_menu_bar_selection_is_not_open_evidence_for_a_nested_item() {
    assert_eq!(
        evidence(false, Some(true), None, None, None),
        MenuOpenState::Unknown
    );
}

#[test]
fn an_onscreen_menu_child_is_open_only_with_visible_nonempty_geometry() {
    for (visible, hidden) in [(Some(true), None), (None, Some(false))] {
        assert_eq!(
            evidence(false, None, visible, hidden, Some(true)),
            MenuOpenState::Open
        );
    }
    assert_eq!(
        evidence(false, None, None, None, Some(true)),
        MenuOpenState::Unknown
    );
    assert_eq!(
        evidence(false, None, Some(true), None, None),
        MenuOpenState::Unknown
    );
}

#[test]
fn hidden_or_zero_sized_menu_children_are_closed_evidence() {
    for (visible, hidden, bounds) in [
        (Some(false), None, None),
        (None, Some(true), None),
        (None, None, Some(false)),
    ] {
        assert_eq!(
            evidence(false, None, visible, hidden, bounds),
            MenuOpenState::Closed
        );
    }
}

#[test]
fn missing_or_contradictory_evidence_is_unknown_so_the_walk_does_not_toggle_an_open_menu() {
    assert_eq!(
        evidence(false, None, None, None, None),
        MenuOpenState::Unknown
    );
    assert_eq!(
        evidence(false, None, Some(true), None, Some(false)),
        MenuOpenState::Unknown
    );
    assert_eq!(
        evidence(true, Some(false), Some(true), None, Some(true)),
        MenuOpenState::Unknown
    );
}
