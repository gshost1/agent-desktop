use super::{MenuOpenStep, missing_submenu_is_leaf, next_step};
use crate::actions::menu_path::menu_open_state::MenuOpenState;

#[test]
fn an_already_open_menu_is_read_without_a_press() {
    assert_eq!(
        next_step(MenuOpenState::Open, true, false, false),
        MenuOpenStep::ReadItems
    );
}

#[test]
fn an_open_state_without_its_menu_element_waits_for_the_element() {
    assert_eq!(
        next_step(MenuOpenState::Open, false, false, false),
        MenuOpenStep::Wait
    );
    assert_eq!(
        next_step(MenuOpenState::Open, false, true, false),
        MenuOpenStep::Wait
    );
    assert_eq!(
        next_step(MenuOpenState::Open, true, true, false),
        MenuOpenStep::ReadItems
    );
}

#[test]
fn a_lazily_vended_menu_is_pressed_from_closed_evidence_then_read_when_complete() {
    let mut pressed = false;
    assert_eq!(
        next_step(MenuOpenState::Closed, false, pressed, false),
        MenuOpenStep::Press
    );
    pressed = true;
    assert_eq!(
        next_step(MenuOpenState::Unknown, false, pressed, false),
        MenuOpenStep::Wait
    );
    assert_eq!(
        next_step(MenuOpenState::Open, false, pressed, false),
        MenuOpenStep::Wait
    );
    assert_eq!(
        next_step(MenuOpenState::Open, true, pressed, false),
        MenuOpenStep::ReadItems
    );
}

#[test]
fn a_rebuilt_menu_element_is_a_gap_after_the_press_not_a_leaf() {
    assert!(!missing_submenu_is_leaf(true, false));
    assert!(missing_submenu_is_leaf(false, false));
    assert!(!missing_submenu_is_leaf(false, true));
    assert_eq!(
        next_step(MenuOpenState::Unknown, false, true, false),
        MenuOpenStep::Wait
    );
}

#[test]
fn an_asynchronous_open_accepts_items_only_after_the_open_state_is_observed() {
    let mut pressed = false;
    assert_eq!(
        next_step(MenuOpenState::Closed, true, pressed, false),
        MenuOpenStep::Press
    );
    pressed = true;
    assert_eq!(
        next_step(MenuOpenState::Closed, true, pressed, false),
        MenuOpenStep::Wait
    );
    assert_eq!(
        next_step(MenuOpenState::Unknown, true, pressed, false),
        MenuOpenStep::Wait
    );
    assert_eq!(
        next_step(MenuOpenState::Open, true, pressed, false),
        MenuOpenStep::ReadItems
    );
}

#[test]
fn a_menu_that_never_proves_open_is_refused() {
    let mut pressed = false;
    assert_eq!(
        next_step(MenuOpenState::Closed, true, pressed, false),
        MenuOpenStep::Press
    );
    pressed = true;
    assert_eq!(
        next_step(MenuOpenState::Closed, true, pressed, false),
        MenuOpenStep::Wait
    );
    assert_eq!(
        next_step(MenuOpenState::Closed, true, pressed, true),
        MenuOpenStep::Refuse
    );
    assert_eq!(
        next_step(MenuOpenState::Unknown, true, false, true),
        MenuOpenStep::Refuse
    );
    assert_eq!(
        next_step(MenuOpenState::Open, false, pressed, true),
        MenuOpenStep::Refuse
    );
}

#[test]
fn an_unknown_state_is_never_pressed_because_the_menu_may_already_be_open() {
    assert_eq!(
        next_step(MenuOpenState::Unknown, true, false, false),
        MenuOpenStep::Wait
    );
}
