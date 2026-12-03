use super::menu_open_state::MenuOpenState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuOpenStep {
    ReadItems,
    Press,
    Wait,
    Refuse,
}

/// Only proven-closed menus are pressed, and only a proven-open menu whose element is present may
/// have its items read.
pub(crate) fn next_step(
    state: MenuOpenState,
    submenu_present: bool,
    pressed: bool,
    wait_expired: bool,
) -> MenuOpenStep {
    if state == MenuOpenState::Open && submenu_present {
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

/// A nested item with no menu element is a leaf only before this walk has pressed it. After that
/// press the same absence is a rebuild or materialization gap, not proof that the item is a leaf.
pub(crate) fn missing_submenu_is_leaf(menu_bar_item: bool, pressed: bool) -> bool {
    !menu_bar_item && !pressed
}

#[cfg(test)]
#[path = "menu_open_gate_tests.rs"]
mod tests;
