use serde_json::json;

use super::VerbError;
use crate::{EngineError, MemorySessionState, RefusalCode, SessionError};

fn engine_refusal(code: RefusalCode, details: Option<serde_json::Value>) -> VerbError {
    let error = EngineError {
        code,
        message: "hover moves the real pointer".into(),
        candidates: Vec::new(),
        details,
    };
    VerbError::engine(error, &mut MemorySessionState::new(), None)
}

#[test]
fn a_pointer_refusal_carries_the_pointer_hint_and_keeps_its_details() {
    let refused = engine_refusal(RefusalCode::PolicyDenied, Some(json!({"needs": "pointer"})));
    assert_eq!(refused.code, "policy_denied");
    assert_eq!(refused.message, "hover moves the real pointer");
    assert_eq!(
        refused.hint.as_deref(),
        Some("add --pointer to let this command move it")
    );
    assert_eq!(refused.details, Some(json!({"needs": "pointer"})));
}

#[test]
fn the_pointer_hint_keys_on_details_needs_not_on_message_text() {
    assert_eq!(engine_refusal(RefusalCode::PolicyDenied, None).hint, None);
    assert_eq!(
        engine_refusal(RefusalCode::PolicyDenied, Some(json!({"needs": "focus"}))).hint,
        None
    );
    assert_eq!(
        engine_refusal(RefusalCode::ActionFailed, Some(json!({"needs": "pointer"}))).hint,
        None
    );
}

#[test]
fn session_errors_map_to_codes_an_agent_can_act_on() {
    let busy = VerbError::from(SessionError::Busy {
        lock: "/state/sessions/default/lock".into(),
    });
    assert_eq!(busy.code, "timeout");
    assert!(busy.hint.unwrap_or_default().contains("still running"));
    let invalid = VerbError::from(SessionError::InvalidId { id: "Work".into() });
    assert_eq!(invalid.code, "usage");
    assert_eq!(invalid.exit_code(), 2);
    let storage = VerbError::from(SessionError::Storage {
        message: "disk full".into(),
    });
    assert_eq!(storage.code, "internal");
}
