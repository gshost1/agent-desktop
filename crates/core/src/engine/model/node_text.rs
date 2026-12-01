use crate::tree::state::{HIDDEN, OFFSCREEN, has_state};
use crate::{AccessibilityNode, Role};

fn non_empty(text: &Option<String>) -> Option<&str> {
    text.as_deref().filter(|text| !text.trim().is_empty())
}

/// The text a leaf shows: its value, else its name, else its description.
pub(crate) fn own_text(node: &AccessibilityNode) -> Option<&str> {
    non_empty(&node.identity.value)
        .or_else(|| non_empty(&node.identity.name))
        .or_else(|| non_empty(&node.identity.description))
}

/// A container's or control's own label: its name, else its description.
pub(crate) fn own_label(node: &AccessibilityNode) -> Option<&str> {
    non_empty(&node.identity.name).or_else(|| non_empty(&node.identity.description))
}

/// The first text any descendant shows, in document order.
pub(crate) fn first_descendant_text(node: &AccessibilityNode) -> Option<&str> {
    node.children
        .iter()
        .find_map(|child| own_text(child).or_else(|| first_descendant_text(child)))
}

/// A control is named by its label, else by its content; an unnamed control keeps an empty name.
pub(crate) fn control_name(node: &AccessibilityNode) -> String {
    own_label(node)
        .or_else(|| first_descendant_text(node))
        .unwrap_or_default()
        .to_string()
}

fn is_option_role(role: &str) -> bool {
    matches!(Role::from_token(role), Role::Option | Role::MenuItem)
}

fn collect_option_names(node: &AccessibilityNode, names: &mut Vec<String>) {
    for child in &node.children {
        if is_option_role(&child.role) {
            names.push(control_name(child));
        } else {
            collect_option_names(child, names);
        }
    }
}

/// The names of the option or menu-item descendants already in the tree; `None` when none were read.
pub(crate) fn option_names(node: &AccessibilityNode) -> Option<Vec<String>> {
    let mut names = Vec::new();
    collect_option_names(node, &mut names);
    (!names.is_empty()).then_some(names)
}

/// False when the platform reports the element off screen or hidden.
pub(crate) fn is_shown(states: &[String]) -> bool {
    !has_state(states, OFFSCREEN) && !has_state(states, HIDDEN)
}
