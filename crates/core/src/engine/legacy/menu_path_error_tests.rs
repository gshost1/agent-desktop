use serde_json::json;

use super::normalize;
use crate::actions::menu_path_request::MenuPathRequest;
use crate::{AdapterError, DeliverySemantics, ErrorCode};

fn request() -> MenuPathRequest {
    MenuPathRequest {
        pid: crate::ProcessId::new(42),
        segments: vec!["File".into(), "Export".into()],
    }
}

fn adapter_error(code: ErrorCode, message: &str, details: serde_json::Value) -> AdapterError {
    AdapterError::new(code, message)
        .with_details(details)
        .with_disposition(DeliverySemantics::not_delivered())
}

#[test]
fn missing_disabled_and_ambiguous_menu_segments_are_rewritten_from_the_path() {
    let missing = adapter_error(
        ErrorCode::ElementNotFound,
        "Menu path segment 2 \"Export\" is not in that menu",
        json!({"kind": "menu_path_not_found", "segment": 1, "available": ["New", "Open…", "Save"], "retryable": false}),
    );
    let missing = normalize(&request(), missing);
    assert_eq!(
        missing.message,
        "no \"Export\" in menu \"File\"; it has: New, Open…, Save"
    );
    assert_eq!(
        missing.details.as_ref().unwrap()["segments"],
        json!(["File", "Export"])
    );

    let disabled = adapter_error(
        ErrorCode::ActionFailed,
        "Menu item \"Export\" (segment 2) is disabled",
        json!({"kind": "target_disabled", "segment": 1, "retryable": false}),
    );
    let disabled = normalize(&request(), disabled);
    assert_eq!(disabled.message, "menu item \"File > Export\" is disabled");

    let ambiguous = adapter_error(
        ErrorCode::AmbiguousTarget,
        "Menu path segment 2 \"Export\" matches more than one item",
        json!({"kind": "menu_path_ambiguous", "segment": 1, "matches": ["Export", "Export…"], "retryable": false}),
    );
    let ambiguous = normalize(&request(), ambiguous);
    assert_eq!(ambiguous.message, "2 items \"Export\" in menu \"File\"");
}
