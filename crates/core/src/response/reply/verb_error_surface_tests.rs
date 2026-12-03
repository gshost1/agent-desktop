use serde_json::{Value, json};

use super::VerbError;
use crate::{
    Anchor, AppId, AppModel, EngineError, EngineLocator, MemorySessionState, NodeId, RefusalCode,
    Target,
};

type SurfaceRow<'a> = (
    RefusalCode,
    &'static str,
    Option<&'a Target>,
    Option<Value>,
    &'static str,
);
type TargetRow = (
    RefusalCode,
    &'static str,
    Vec<&'static str>,
    Option<Value>,
    &'static str,
);

fn app() -> AppId {
    AppId {
        pid: 1,
        name: "Editor".into(),
        bundle_id: None,
        started_ms: 1,
    }
}

fn locate(name: &str) -> Target {
    Target::Locate {
        locator: EngineLocator::Match {
            name: Some(name.into()),
            role: None,
            text: None,
            within: None,
            nth: None,
            after: None,
        },
    }
}

fn model(role: &str, name: &str, states: &[&str], options: Value) -> AppModel {
    serde_json::from_value(json!({
        "app": app(),
        "version": 7,
        "windows": [{
            "id": 10,
            "kind": "window",
            "title": "Window",
            "on_screen": true,
            "body": {"id": 11, "kind": "group", "label": null, "rows_below": null, "items": [
                {"type": "control", "id": 32, "stable": {"key": "save", "ambiguous": false},
                 "name": name, "role": role, "value": null, "rebound": false,
                 "state": {"states": states, "options": options, "actions": [], "visible": true}}
            ]}
        }],
        "menubar": null,
        "focused": null,
        "truncated": null
    }))
    .unwrap()
}

fn render(
    code: RefusalCode,
    raw: &str,
    target: Option<&Target>,
    details: Option<Value>,
    model: &AppModel,
) -> VerbError {
    let error = EngineError {
        code,
        message: raw.into(),
        candidates: Vec::new(),
        details,
    };
    let mut state = MemorySessionState::new();
    let mut error =
        VerbError::engine_for_target(error, &mut state, Some(&app()), Some(model), target);
    error.pin_to_verb("snap");
    error
}

fn assert_row(
    code: RefusalCode,
    raw: &str,
    target: Option<&Target>,
    details: Option<Value>,
    expected: &str,
) {
    let model = model("button", "Save", &[], Value::Null);
    assert_eq!(render(code, raw, target, details, &model).message, expected);
}

#[test]
fn every_refusal_code_renders_its_pinned_surface_form() {
    let nth = Target::Locate {
        locator: EngineLocator::Match {
            name: Some("Edit".into()),
            role: None,
            text: None,
            within: None,
            nth: Some(5),
            after: None,
        },
    };
    let scoped = Target::Locate {
        locator: EngineLocator::Match {
            name: Some("Save".into()),
            role: None,
            text: None,
            within: Some(Anchor::Text {
                text: "Order 4411".into(),
            }),
            nth: None,
            after: None,
        },
    };
    let sav = locate("Sav");
    let edit = locate("Edit");
    let malformed = json!({"ref": "e1x"});
    let missing_app = json!({"name": "Txt Edit", "running": ["TextEdit", "Finder"]});
    let missing_window = json!({"window": 3, "count": 2});
    let menu = json!({"kind": "menu_path_not_found", "segment": 1, "segments": ["File", "Export"],
        "available": ["New", "Open…", "Save", "Save As…", "Close"]});
    let rows: Vec<SurfaceRow<'_>> = vec![
        (
            RefusalCode::LocateNotFound,
            "Locator matched no targets",
            Some(&sav),
            None,
            "no control matches \"Sav\"",
        ),
        (
            RefusalCode::LocateAmbiguous,
            "Locator matched multiple targets",
            Some(&edit),
            Some(json!({"match_count": 3})),
            "3 controls match \"Edit\"",
        ),
        (
            RefusalCode::LocateNthOutOfRange,
            "Locator index is out of range",
            Some(&nth),
            Some(json!({"match_count": 3})),
            "\"Edit\" nth 5 asks past the 3 matches",
        ),
        (
            RefusalCode::LocateScopeNotFound,
            "Locator scope was not found",
            Some(&scoped),
            None,
            "no text \"Order 4411\" to look near",
        ),
        (
            RefusalCode::DeadlineBeforeSend,
            "Operation exceeded its deadline",
            None,
            None,
            "the time limit ran out before anything was sent",
        ),
        (
            RefusalCode::RefMalformed,
            "bad ref",
            None,
            Some(malformed),
            "\"e1x\" is not a ref; refs look like e12",
        ),
        (
            RefusalCode::StaleRef,
            "Target is no longer available",
            Some(&Target::Id { id: NodeId(32) }),
            None,
            "e1 is gone",
        ),
        (
            RefusalCode::AppNotFound,
            "application lookup failed",
            None,
            Some(missing_app),
            "no app named \"Txt Edit\"; running: TextEdit, Finder",
        ),
        (
            RefusalCode::WindowNotFound,
            "Window is no longer available",
            None,
            Some(missing_window),
            "Editor has no window 3; it has 2",
        ),
        (
            RefusalCode::MenuPathNotFound,
            "Menu path segment 2 is absent",
            None,
            Some(menu),
            "no \"Export\" in menu \"File\"; it has: New, Open…, Save, Save As…, Close",
        ),
        (
            RefusalCode::PermDenied,
            "access denied",
            None,
            None,
            "Accessibility is off for this terminal",
        ),
        (
            RefusalCode::AppUnresponsive,
            "AX window is busy",
            None,
            None,
            "Editor did not answer in 5s",
        ),
        (
            RefusalCode::Timeout,
            "Operation exceeded its deadline",
            None,
            None,
            "the time limit ran out while reading Editor",
        ),
        (
            RefusalCode::InvalidArgs,
            "the engine refused the arguments",
            None,
            None,
            "the engine refused the arguments",
        ),
        (
            RefusalCode::PolicyDenied,
            "a policy refusal",
            None,
            None,
            "a policy refusal",
        ),
        (
            RefusalCode::PlatformNotSupported,
            "model is not supported on this platform",
            None,
            None,
            "snap needs macOS",
        ),
        (
            RefusalCode::Internal,
            "unexpected engine failure",
            None,
            None,
            "unexpected engine failure",
        ),
    ];
    for (code, raw, target, details, expected) in rows {
        assert_row(code, raw, target, details, expected);
    }
}

#[test]
fn target_refusal_rows_render_from_the_target_token_and_details() {
    let id = Target::Id { id: NodeId(32) };
    let rows: Vec<TargetRow> = vec![
        (
            RefusalCode::ElementDisabled,
            "button",
            vec!["disabled"],
            None,
            "[e1 button Save (disabled)] is disabled",
        ),
        (
            RefusalCode::ElementHidden,
            "button",
            vec![],
            None,
            "[e1 button Save] is not visible",
        ),
        (
            RefusalCode::ElementReadonly,
            "button",
            vec!["readonly"],
            None,
            "[e1 button Save (readonly)] is read-only",
        ),
        (
            RefusalCode::ElementZeroSize,
            "button",
            vec![],
            None,
            "[e1 button Save] has no size on screen",
        ),
        (
            RefusalCode::ElementNotPressable,
            "button",
            vec![],
            None,
            "[e1 button Save] takes no input",
        ),
        (
            RefusalCode::NotEditable,
            "button",
            vec![],
            None,
            "[e1 button Save] takes no text",
        ),
        (
            RefusalCode::ActionNotSupported,
            "button",
            vec![],
            Some(json!({"operation": "expand"})),
            "[e1 button Save] takes no expand",
        ),
        (
            RefusalCode::ActionFailed,
            "button",
            vec![],
            Some(json!({"operation": "press"})),
            "Editor refused the press on [e1 button Save]",
        ),
    ];
    for (code, role, states, details, expected) in rows {
        let model = model(role, "Save", &states, Value::Null);
        let error = render(
            code,
            "the element refused the action",
            Some(&id),
            details,
            &model,
        );
        assert_eq!(error.message, expected);
    }
    let select = model("select", "Size", &[], json!(["S", "M", "L"]));
    let unavailable = render(
        RefusalCode::OptionUnavailable,
        "the requested option is not a single available choice",
        Some(&id),
        Some(json!({"option": "XL", "options": ["S", "M", "L"]})),
        &select,
    );
    assert_eq!(
        unavailable.message,
        "[e1 select Size] has no option \"XL\"; options: S | M | L"
    );
    let ambiguous = render(
        RefusalCode::OptionAmbiguous,
        "the requested option is not a single available choice",
        Some(&id),
        Some(json!({"option": "M", "matches": ["M", "M/L"]})),
        &select,
    );
    assert_eq!(
        ambiguous.message,
        "2 options of [e1 select Size] match \"M\": M, M/L"
    );
}
