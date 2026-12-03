use super::*;

fn node(role: &str, label: Option<&str>, children: Vec<ScanNode>) -> ScanNode {
    ScanNode {
        role: Some(role.into()),
        subrole: None,
        evidence: NameEvidence {
            native_title: label.map(str::to_owned),
            ..NameEvidence::default()
        },
        name: None,
        value: (role == "AXStaticText")
            .then(|| label.map(str::to_owned))
            .flatten(),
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

#[test]
fn role_read_errors_never_permit_a_value_read() {
    for error in [
        accessibility_sys::kAXErrorNoValue,
        accessibility_sys::kAXErrorAttributeUnsupported,
        accessibility_sys::kAXErrorFailure,
    ] {
        let (complete, subrole_answered) =
            scan_slot_error_answer(crate::tree::properties::node_attribute_status::ROLE, error);
        assert!(!complete);
        assert!(!agent_desktop_core::scan_value_permitted(
            None,
            None,
            subrole_answered,
            true,
        ));
    }
}

#[test]
fn absent_subrole_answers_permit_values_only_on_positive_nonsecure_roles() {
    let (_, subrole_answered) = scan_slot_error_answer(
        crate::tree::properties::node_attribute_status::SUBROLE,
        accessibility_sys::kAXErrorNoValue,
    );
    assert!(subrole_answered);
    assert!(agent_desktop_core::scan_value_permitted(
        Some("AXTextField"),
        None,
        subrole_answered,
        true,
    ));
    assert!(!agent_desktop_core::scan_value_permitted(
        Some("AXSecureTextField"),
        None,
        subrole_answered,
        true,
    ));
    assert!(!agent_desktop_core::scan_value_permitted(
        None,
        None,
        subrole_answered,
        true,
    ));
}

#[test]
fn ancestor_path_cycle_detection_uses_pointer_identity_not_a_global_visited_set() {
    let parent = AXElement(1usize as _);
    let child = AXElement(2usize as _);
    let reused = AXElement(1usize as _);
    let ancestors = vec![parent];
    assert!(scan_cycle_detected(&ancestors, &reused));
    assert!(!scan_cycle_detected(&ancestors, &child));
    std::mem::forget(ancestors);
    std::mem::forget(child);
    std::mem::forget(reused);
}
