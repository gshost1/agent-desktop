use super::*;

fn node(role: &str, label: Option<&str>, children: Vec<ScanNode>) -> ScanNode {
    ScanNode {
        role: Some(role.into()),
        subrole: None,
        name: None,
        value: None,
        label_text: label.map(str::to_owned),
        children,
        complete: true,
    }
}

#[test]
fn scan_names_use_the_shared_description_before_child_label_precedence() {
    let mut texts: [Option<String>; 23] = Default::default();
    texts[crate::tree::properties::node_attribute_status::DESCRIPTION] = Some("Open".into());
    let children = vec![node("AXStaticText", Some("Save"), vec![])];
    let (evidence, complete) = scan_name_evidence(&texts, Some("AXButton"), None, None, &children);

    assert!(complete);
    assert_eq!(
        agent_desktop_core::resolve_name(&evidence, &agent_desktop_core::NameSlotStatus::default()),
        LocatorField::Known("Open".into())
    );
}

#[test]
fn a_label_bearing_child_past_the_scan_cap_makes_the_label_incomplete() {
    let mut children = vec![node("AXStaticText", Some("one"), vec![])];
    while children.len() < crate::tree::child_labels::MAX_LABEL_ELEMENTS {
        children.push(node("AXButton", None, vec![]));
    }
    children.push(node("AXStaticText", Some("sixth"), vec![]));

    let (_, complete) = scan_child_label(&children);

    assert!(!complete);
}

#[test]
fn a_non_label_child_past_the_scan_cap_does_not_cloud_complete_labels() {
    let mut children = vec![node("AXStaticText", Some("one"), vec![])];
    while children.len() < crate::tree::child_labels::MAX_LABEL_ELEMENTS {
        children.push(node("AXButton", None, vec![]));
    }
    children.push(node("AXButton", None, vec![]));

    let (label, complete) = scan_child_label(&children);

    assert!(complete);
    assert_eq!(label.as_deref(), Some("one"));
}
