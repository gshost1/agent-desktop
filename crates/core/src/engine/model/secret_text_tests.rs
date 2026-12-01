use super::without_secrets;
use crate::engine::model::model_test_support::{named_node, node};
use crate::tree::state::{SECURE, SECURE_VALUE_MASK};
use std::borrow::Cow;

const PASSWORD: &str = "hunter2-correct-horse";

fn secure_field() -> crate::AccessibilityNode {
    let mut field = node("textfield");
    field.identity.name = Some(PASSWORD.to_string());
    field.identity.description = Some(format!("typed {PASSWORD}"));
    field.identity.value = Some(PASSWORD.to_string());
    field.presentation.states = vec![SECURE.to_string()];
    let mut echo = named_node("statictext", PASSWORD);
    echo.identity.value = Some(PASSWORD.to_string());
    field.children = vec![echo];
    field
}

#[test]
fn a_tree_without_a_secure_node_is_borrowed_unchanged() {
    let mut root = node("window");
    root.children = vec![named_node("button", "Save")];
    assert!(matches!(without_secrets(&root), Cow::Borrowed(_)));
}

#[test]
fn a_secure_field_keeps_only_the_mask_and_its_subtree_loses_its_text() {
    let mut root = node("window");
    root.children = vec![named_node("statictext", "Password"), secure_field()];
    let safe = without_secrets(&root);
    let json = serde_json::to_string(safe.as_ref()).unwrap();
    assert!(!json.contains(PASSWORD), "{json}");
    let field = &safe.children[1];
    assert_eq!(field.identity.value.as_deref(), Some(SECURE_VALUE_MASK));
    assert_eq!(field.identity.name, None);
    assert_eq!(field.identity.description, None);
    assert_eq!(safe.children[0].identity.name.as_deref(), Some("Password"));
}

#[test]
fn an_empty_secure_field_has_no_value_and_keeps_a_label_that_is_not_its_value() {
    let mut field = named_node("textfield", "Password");
    field.identity.value = Some(String::new());
    field.presentation.states = vec![SECURE.to_string()];
    let safe = without_secrets(&field);
    assert_eq!(safe.identity.value, None);
    assert_eq!(safe.identity.name.as_deref(), Some("Password"));
}
