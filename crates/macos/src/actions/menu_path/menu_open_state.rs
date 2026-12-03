#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuOpenState {
    Open,
    Closed,
    Unknown,
}

/// Combines independent open and closed evidence. Contradictory evidence is unknown rather than a reason to press
/// a menu that may already be open.
pub(crate) fn evidence(
    menu_bar_item: bool,
    selected: Option<bool>,
    visible: Option<bool>,
    hidden: Option<bool>,
    positive_bounds: Option<bool>,
) -> MenuOpenState {
    let visibility_positive = visible == Some(true) || hidden == Some(false);
    let mut open = visibility_positive && positive_bounds == Some(true);
    let mut closed =
        visible == Some(false) || hidden == Some(true) || positive_bounds == Some(false);
    let mut positive_signal = visibility_positive;
    if menu_bar_item {
        open |= selected == Some(true);
        closed |= selected == Some(false);
        positive_signal |= selected == Some(true);
    }
    if positive_signal && closed {
        return MenuOpenState::Unknown;
    }
    match (open, closed) {
        (true, false) => MenuOpenState::Open,
        (false, true) => MenuOpenState::Closed,
        _ => MenuOpenState::Unknown,
    }
}

#[cfg(test)]
#[path = "menu_open_state_tests.rs"]
mod tests;
