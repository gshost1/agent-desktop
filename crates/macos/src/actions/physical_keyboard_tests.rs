use super::ensure_keyboard_policy;
use agent_desktop_core::{
    DeliverySemantics, ErrorCode, FOCUS_FALLBACK_DENIED_KIND, InteractionPolicy,
};

#[test]
fn keyboard_fallback_without_focus_permission_refuses_before_delivery() {
    let error = ensure_keyboard_policy(InteractionPolicy::headless()).unwrap_err();
    assert_eq!(error.code, ErrorCode::PolicyDenied);
    assert_eq!(error.disposition, DeliverySemantics::NotDelivered);
    assert_eq!(error.details.unwrap()["kind"], FOCUS_FALLBACK_DENIED_KIND);
    assert!(ensure_keyboard_policy(InteractionPolicy::focus_fallback()).is_ok());
}
