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
fn a_menu_path_ambiguity_uses_the_menu_form_without_a_control_locator_hint() {
    let error = EngineError {
        code: RefusalCode::LocateAmbiguous,
        message: "Menu path segment 2 \"Export\" matches more than one item".into(),
        candidates: Vec::new(),
        details: Some(json!({
            "kind": "menu_path_ambiguous",
            "segment": 1,
            "segments": ["File", "Export"],
            "matches": ["Export", "Export…"]
        })),
    };
    let error = VerbError::engine(error, &mut MemorySessionState::new(), None);
    assert_eq!(error.message, "2 items \"Export\" in menu \"File\"");
    assert_eq!(error.hint, None);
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
    let target = crate::Target::Locate {
        locator: crate::EngineLocator::Match {
            name: Some("Edit".into()),
            role: None,
            text: None,
            within: None,
            nth: None,
            after: None,
        },
    };
    let mut state = MemorySessionState::new();
    let error =
        VerbError::engine_for_target(error, &mut state, Some(&app), Some(&model), Some(&target));
    assert_eq!(
        error.message,
        "3 controls match \"Edit\": [list Files], \"anchor\", [e1 button Save]"
    );
    assert_eq!(error.details.unwrap()["candidates"], json!(["e1"]));
    assert_eq!(state.next_number().to_string(), "e2");
}

#[test]
fn a_target_refusal_without_operation_details_does_not_use_the_message_as_the_operation() {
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
        code: RefusalCode::ActionFailed,
        message: "Element is not actionable".into(),
        candidates: Vec::new(),
        details: None,
    };
    let mut state = MemorySessionState::new();
    let error = VerbError::engine_for_target(
        error,
        &mut state,
        Some(&app),
        Some(&model),
        Some(&crate::Target::Id { id: NodeId(32) }),
    );
    assert_eq!(
        error.message,
        "Editor refused the action on [e1 button Save]"
    );
}

#[test]
fn a_single_action_refusal_candidate_can_supply_the_target_identity() {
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
        code: RefusalCode::ActionNotSupported,
        message: "Element is not actionable".into(),
        candidates: vec![NodeId(32)],
        details: None,
    };
    let target = crate::Target::Locate {
        locator: crate::EngineLocator::Match {
            name: Some("Save".into()),
            role: None,
            text: None,
            within: None,
            nth: None,
            after: None,
        },
    };
    let mut state = MemorySessionState::new();
    let error =
        VerbError::engine_for_target(error, &mut state, Some(&app), Some(&model), Some(&target));
    assert_eq!(error.message, "[e1 button Save] takes no action");
}

#[test]
fn unavailable_options_use_control_token_separators() {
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
                {"type": "control", "id": 32, "stable": {"key": "size", "ambiguous": false},
                 "name": "Size", "role": "select", "value": "S", "rebound": false,
                 "state": {"states": [], "options": ["S", "M", "L"], "actions": [], "visible": true}}
            ]}
        }],
        "menubar": null,
        "focused": null,
        "truncated": null
    }))
    .unwrap();
    let error = EngineError {
        code: RefusalCode::OptionUnavailable,
        message: "the requested option is not a single available choice".into(),
        candidates: vec![NodeId(32)],
        details: Some(json!({"option": "XL", "options": ["S", "M", "L"]})),
    };
    let mut state = MemorySessionState::new();
    let error = VerbError::engine_for_target(
        error,
        &mut state,
        Some(&app),
        Some(&model),
        Some(&crate::Target::Id { id: NodeId(32) }),
    );
    assert_eq!(
        error.message,
        "[e1 select Size] has no option \"XL\"; options: S | M | L"
    );
}

#[test]
fn ambiguous_options_use_shared_option_escaping_and_one_line() {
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
                {"type": "control", "id": 32, "stable": {"key": "size", "ambiguous": false},
                 "name": "Size", "role": "select", "value": "S", "rebound": false,
                 "state": {"states": [], "options": ["S", "M", "L"], "actions": [], "visible": true}}
            ]}
        }],
        "menubar": null,
        "focused": null,
        "truncated": null
    }))
    .unwrap();
    let error = EngineError {
        code: RefusalCode::OptionAmbiguous,
        message: "the requested option is not a single available choice".into(),
        candidates: vec![NodeId(32)],
        details: Some(json!({
            "option": "M",
            "matches": ["M\nLarge", "M|L", "M[XL]"]
        })),
    };
    let mut state = MemorySessionState::new();
    let error = VerbError::engine_for_target(
        error,
        &mut state,
        Some(&app),
        Some(&model),
        Some(&crate::Target::Id { id: NodeId(32) }),
    );
    assert_eq!(
        error.message,
        "3 options of [e1 select Size] match \"M\": M Large, M\\|L, M\\[XL\\]"
    );
    assert!(!error.message.contains('\n'));
}

#[test]
fn only_printed_candidates_take_ref_numbers() {
    let app = crate::AppId {
        pid: 1,
        name: "Editor".into(),
        bundle_id: None,
        started_ms: 1,
    };
    let controls: Vec<_> = (21..=25)
        .map(|id| {
            json!({"type": "control", "id": id, "stable": {"key": format!("k{id}"), "ambiguous": false},
                   "name": format!("Edit {id}"), "role": "button", "value": null, "rebound": false,
                   "state": {"states": [], "options": null, "actions": [], "visible": true}})
        })
        .collect();
    let model: AppModel = serde_json::from_value(json!({
        "app": app,
        "version": 7,
        "windows": [{
            "id": 10,
            "kind": "window",
            "title": "Window",
            "on_screen": true,
            "body": {"id": 11, "kind": "group", "label": null, "rows_below": null, "items": controls}
        }],
        "menubar": null,
        "focused": null,
        "truncated": null
    }))
    .unwrap();
    let error = EngineError {
        code: RefusalCode::LocateAmbiguous,
        message: "5 controls match \"Edit\"".into(),
        candidates: (21..=25).map(NodeId).collect(),
        details: None,
    };
    let target = crate::Target::Locate {
        locator: crate::EngineLocator::Match {
            name: Some("Edit".into()),
            role: None,
            text: None,
            within: None,
            nth: None,
            after: None,
        },
    };
    let mut state = MemorySessionState::new();
    let error =
        VerbError::engine_for_target(error, &mut state, Some(&app), Some(&model), Some(&target));
    assert_eq!(
        error.message,
        "5 controls match \"Edit\": [e1 button Edit 21], [e2 button Edit 22], [e3 button Edit 23], … 2 more"
    );
    assert_eq!(
        error.details.unwrap()["candidates"],
        json!(["e1", "e2", "e3"])
    );
    assert_eq!(state.next_number().to_string(), "e4");
}
