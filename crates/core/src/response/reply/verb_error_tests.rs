use serde_json::json;

use super::VerbError;
use crate::{
    AppModel, EngineError, MemorySessionState, NodeId, RefusalCode, SessionError, SessionState,
};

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

#[test]
fn non_control_candidates_print_without_refs_or_numbers() {
    let app = crate::AppId {
        pid: 1,
        name: "Editor".into(),
        bundle_id: None,
        started_ms: 1,
    };
    let model: AppModel = serde_json::from_value(json!({
        "app": app,
        "version": 7,
        "windows": [{
            "id": 10,
            "kind": "window",
            "title": "Window",
            "on_screen": true,
            "body": {"id": 11, "kind": "group", "label": null, "rows_below": null, "items": [
                {"type": "block", "id": 30, "kind": "list", "label": "Files", "items": [], "rows_below": null},
                {"type": "text", "id": 31, "text": "anchor"},
                {"type": "control", "id": 32, "stable": {"key": "save", "ambiguous": false},
                 "name": "Save", "role": "button", "value": null, "rebound": false,
                 "state": {"states": [], "options": null, "actions": [], "visible": true}}
            ]}
        }],
        "menubar": null,
        "focused": null,
        "truncated": null
    }))
    .unwrap();
    let error = EngineError {
        code: RefusalCode::LocateAmbiguous,
        message: "3 controls match \"Edit\"".into(),
        candidates: vec![NodeId(30), NodeId(31), NodeId(32)],
        details: None,
    };
    let mut state = MemorySessionState::new();
    let error = VerbError::engine_with_model(error, &mut state, Some(&app), Some(&model));
    assert_eq!(
        error.message,
        "3 controls match \"Edit\": [list Files], \"anchor\", [e1 button Save]"
    );
    assert_eq!(error.details.unwrap()["candidates"], json!(["e1"]));
    assert_eq!(state.next_number().to_string(), "e2");
}
