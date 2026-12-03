use super::menu_open_state::MenuOpenState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuOpenStep {
    ReadItems,
    Press,
    Wait,
    Refuse,
}

/// Only proven-closed menus are pressed, and only proven-open menus may have their items read.
pub(crate) fn next_step(state: MenuOpenState, pressed: bool, wait_expired: bool) -> MenuOpenStep {
    if state == MenuOpenState::Open {
        return MenuOpenStep::ReadItems;
    }
    if wait_expired {
        return MenuOpenStep::Refuse;
    }
    if state == MenuOpenState::Closed && !pressed {
        return MenuOpenStep::Press;
    }
    MenuOpenStep::Wait
}

#[cfg(test)]
#[path = "menu_open_gate_tests.rs"]
mod tests;
