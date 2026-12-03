use serde_json::json;

use super::normalize;
use crate::actions::menu_path_request::MenuPathRequest;
use crate::engine::legacy::fake_adapter::FakeAdapter;
use crate::engine::legacy::legacy_engine::LegacyEngine;
use crate::engine::legacy::legacy_home::LegacyHome;
use crate::{
    AdapterError, AppId, Deadline, DeliverySemantics, Engine, EngineAction, EngineLocator,
    ErrorCode, PointerButton, RefusalCode, Target,
};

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

fn menu_path() -> EngineLocator {
    EngineLocator::MenuPath {
        segments: vec!["File".into(), "Export…".into()],
    }
}

fn click() -> EngineAction {
    EngineAction::Click {
        count: 1,
        button: PointerButton::Left,
    }
}

fn fixture() -> (LegacyEngine<FakeAdapter>, AppId, Deadline) {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    (engine, app, deadline)
}

fn mac_menu_refusal(kind: &str) -> AdapterError {
    let (code, message, details) = match kind {
        "menu_path_not_found" => (
            crate::ErrorCode::ElementNotFound,
            "Menu path segment 2 \"Export…\" is not in that menu",
            serde_json::json!({"kind": kind, "segment": 1, "available": ["New", "Open…", "Save"], "retryable": false}),
        ),
        "target_disabled" => (
            crate::ErrorCode::ActionFailed,
            "Menu item \"Export…\" (segment 2) is disabled",
            serde_json::json!({"kind": kind, "segment": 1, "retryable": false}),
        ),
        _ => (
            crate::ErrorCode::AmbiguousTarget,
            "Menu path segment 2 \"Export…\" matches more than one item",
            serde_json::json!({"kind": kind, "segment": 1, "matches": ["Export…", "Export"], "retryable": false}),
        ),
    };
    AdapterError::new(code, message)
        .with_details(details)
        .unsent()
}

#[test]
fn menu_path_refusals_preserve_codes_without_dispatching_a_press() {
    let _home = LegacyHome::new();
    let (engine, app, deadline) = fixture();
    let target = Target::Locate {
        locator: menu_path(),
    };
    for (kind, code) in [
        ("menu_path_not_found", RefusalCode::MenuPathNotFound),
        ("target_disabled", RefusalCode::ElementDisabled),
        ("menu_path_ambiguous", RefusalCode::LocateAmbiguous),
    ] {
        engine.adapter.seams.lock().unwrap().menu_result = Some(Err(mac_menu_refusal(kind)));
        let error = engine.act(&app, &target, &click(), &deadline).unwrap_err();
        assert_eq!(error.code, code);
        let details = error.details.clone().unwrap();
        assert_eq!(details["kind"], kind);
        assert_eq!(details["segments"], serde_json::json!(["File", "Export…"]));
        assert!(!error.message.starts_with("Menu path segment"), "{error:?}");
        assert!(!error.message.starts_with("Menu item"), "{error:?}");
        let seams = engine.adapter.seams.lock().unwrap();
        assert!(seams.menu_result.is_none());
        assert!(seams.menus.is_empty());
        assert!(engine.adapter.actions.lock().unwrap().is_empty());
    }
    assert_eq!(*engine.adapter.reads.lock().unwrap(), ["w-1", "w-1", "w-1"]);
}
