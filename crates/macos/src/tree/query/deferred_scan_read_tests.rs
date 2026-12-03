use super::*;

#[test]
fn scan_child_labels_match_whitespace_dedup_and_sole_textfield() {
    let mut usage = crate::tree::observation_usage::ObservationUsage::new(
        agent_desktop_core::ObservationBudget::default(),
    );
    let (label, complete) = crate::tree::child_labels::join_unique_labels(
        ["Run".to_owned(), "Run  ".to_owned()],
        &mut usage,
    );
    assert!(complete);
    assert_eq!(label.as_deref(), Some("Run"));
    assert_eq!(
        crate::tree::child_field_name::field_name(None, true, Some("Doc".into()), true),
        Some("Doc".into())
    );
    assert_eq!(
        crate::tree::child_field_name::field_name(
            Some("AXSecureTextField"),
            true,
            Some("secret".into()),
            true,
        ),
        None
    );
}

#[test]
fn scan_slot_errors_keep_role_reads_fail_closed() {
    for error in [
        accessibility_sys::kAXErrorNoValue,
        accessibility_sys::kAXErrorAttributeUnsupported,
        accessibility_sys::kAXErrorFailure,
    ] {
        let (complete, _) =
            scan_slot_error_answer(crate::tree::properties::node_attribute_status::ROLE, error);
        assert!(!complete || error == accessibility_sys::kAXErrorNoValue);
    }
}

#[test]
fn absent_subrole_answers_but_secure_roles_never_read_values() {
    let (_, subrole_answered) = scan_slot_error_answer(
        crate::tree::properties::node_attribute_status::SUBROLE,
        accessibility_sys::kAXErrorNoValue,
    );
    assert!(subrole_answered);
    let requirements = agent_desktop_core::EvidenceRequirements {
        value: true,
        ..agent_desktop_core::EvidenceRequirements::default()
    };
    assert!(
        !crate::tree::properties::node_attribute_names::should_read_value(
            requirements,
            Some("AXSecureTextField"),
            None,
            true,
            subrole_answered,
        )
    );
    assert!(
        crate::tree::properties::node_attribute_names::should_read_value(
            requirements,
            Some("AXTextField"),
            None,
            true,
            subrole_answered,
        )
    );
}
