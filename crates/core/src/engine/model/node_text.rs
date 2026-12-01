use crate::tree::state::{HIDDEN, OFFSCREEN, SECURE, SECURE_VALUE_MASK, has_state};
use crate::{AccessibilityNode, Role};

fn non_empty(text: &Option<String>) -> Option<&str> {
    text.as_deref().filter(|text| !text.trim().is_empty())
}

/// The value the model shows: a secure field's value is the fixed mask when it holds anything, whatever the
/// platform handed over, so the real text never reaches a model, a change, a search hit or a read.
pub(crate) fn shown_value(node: &AccessibilityNode) -> Option<&str> {
    if has_state(&node.presentation.states, SECURE) {
        return non_empty(&node.identity.value).map(|_| SECURE_VALUE_MASK);
    }
    node.identity.value.as_deref()
}

/// The text a leaf shows: its value, else its name, else its description.
pub(crate) fn own_text(node: &AccessibilityNode) -> Option<&str> {
    shown_value(node)
        .filter(|text| !text.trim().is_empty())
        .or_else(|| non_empty(&node.identity.name))
        .or_else(|| non_empty(&node.identity.description))
}

/// The text a text item shows: `label: value` when a leaf carries a label different from its value (a status
/// readout), so both read and match; otherwise its own text. The label is the name, else, for static text only,
/// the description: a platform that names static text by its value carries the author's label there, while a
/// heading's or paragraph's description is a tooltip, not a label.
pub(crate) fn leaf_text(node: &AccessibilityNode) -> Option<String> {
    let Some(value) = shown_value(node).filter(|text| !text.trim().is_empty()) else {
        return own_text(node).map(str::to_string);
    };
    let description =
        (Role::from_token(&node.role) == Role::StaticText).then_some(&node.identity.description);
    let label = std::iter::once(&node.identity.name)
        .chain(description)
        .filter_map(non_empty)
        .find(|label| label.trim() != value.trim());
    Some(match label {
        Some(label) => format!("{label}: {value}"),
        None => value.to_string(),
    })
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
