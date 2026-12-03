use super::{MenuOpenStep, next_step};
use crate::actions::menu_path::menu_open_state::MenuOpenState;

#[test]
fn an_already_open_menu_is_read_without_a_press() {
    assert_eq!(
        next_step(MenuOpenState::Open, false, false),
        MenuOpenStep::ReadItems
    );
}

#[test]
fn an_asynchronous_open_accepts_items_only_after_the_open_state_is_observed() {
    let mut pressed = false;
    assert_eq!(
        next_step(MenuOpenState::Closed, pressed, false),
        MenuOpenStep::Press
    );
    pressed = true;
    assert_eq!(
        next_step(MenuOpenState::Closed, pressed, false),
        MenuOpenStep::Wait
    );
    assert_eq!(
        next_step(MenuOpenState::Unknown, pressed, false),
        MenuOpenStep::Wait
    );
    assert_eq!(
        next_step(MenuOpenState::Open, pressed, false),
        MenuOpenStep::ReadItems
    );
}

#[test]
fn a_menu_that_never_proves_open_is_refused() {
    let mut pressed = false;
    assert_eq!(
        next_step(MenuOpenState::Closed, pressed, false),
        MenuOpenStep::Press
    );
    pressed = true;
    assert_eq!(
        next_step(MenuOpenState::Closed, pressed, false),
        MenuOpenStep::Wait
    );
    assert_eq!(
        next_step(MenuOpenState::Closed, pressed, true),
        MenuOpenStep::Refuse
    );
    assert_eq!(
        next_step(MenuOpenState::Unknown, false, true),
        MenuOpenStep::Refuse
    );
}

#[test]
fn an_unknown_state_is_never_pressed_because_the_menu_may_already_be_open() {
    assert_eq!(
        next_step(MenuOpenState::Unknown, false, false),
        MenuOpenStep::Wait
    );
}
