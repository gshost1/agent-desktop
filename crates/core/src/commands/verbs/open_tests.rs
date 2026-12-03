use serde_json::json;

use crate::{
    AppId, Deadline, EngineCall, EngineError, MemorySessionState, RecordedCall, RecordedResult,
    RefusalCode, SessionState,
};

use super::super::{test_support::*, verb::Verb};

fn observe_refused(app: &AppId, code: RefusalCode) -> RecordedCall {
    RecordedCall {
        call: EngineCall::Observe {
            app: app.clone(),
            window: None,
            since: None,
        },
        result: RecordedResult::Err {
            error: EngineError {
                code,
                message: "no window yet".into(),
                candidates: vec![],
                details: None,
            },
        },
    }
}

fn launched(app: &AppId) -> RecordedCall {
    record(
        EngineCall::Launch {
            name: app.name.clone(),
        },
        app,
    )
}

fn open(
    app: &AppId,
    calls: Vec<RecordedCall>,
) -> (Result<serde_json::Value, String>, MemorySessionState) {
    let engine = replay(calls);
    let mut state = MemorySessionState::new();
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    let result = Verb::Open {
        name: Some(app.name.clone()),
        window: None,
    }
    .execute(&mut ctx)
    .map(|reply| reply.data())
    .map_err(|error| error.code);
    assert_eq!(engine.remaining(), 0);
    (result, state)
}

#[test]
fn a_launched_app_whose_window_is_not_ready_is_reported_pending_not_timed_out() {
    let app = app(1, "Editor");
    let (data, state) = open(
        &app,
        vec![launched(&app), observe_refused(&app, RefusalCode::Timeout)],
    );
    let data = data.unwrap();
    assert_eq!(data["apps"][0]["window_pending"], json!(true));
    assert_eq!(data["apps"][0]["app"]["name"], json!("Editor"));
    assert!(data["apps"][0].get("error").is_none());
    assert_eq!(state.current_app(), Some(app));
}

#[test]
fn other_observation_refusals_after_a_launch_still_fail() {
    for (code, name) in [
        (RefusalCode::AppUnresponsive, "app_unresponsive"),
        (RefusalCode::WindowNotFound, "window_not_found"),
    ] {
        let app = app(1, "Editor");
        let (result, _) = open(&app, vec![launched(&app), observe_refused(&app, code)]);
        assert_eq!(result.unwrap_err(), name);
    }
}

#[test]
fn a_window_that_is_ready_prints_the_view_with_no_pending_flag() {
    let app = app(1, "Editor");
    let (data, _) = open(&app, vec![launched(&app), observed(&app, None, vec![])]);
    let data = data.unwrap();
    assert!(data.get("apps").is_none());
    assert_eq!(data["view"]["app"]["name"], "Editor");
}

#[test]
fn a_launch_refusal_names_the_request_and_running_apps() {
    let running = vec![app(1, "TextEdit"), app(2, "Finder")];
    let requested = "Txt Edit";
    let calls = vec![
        RecordedCall {
            call: EngineCall::Launch {
                name: requested.into(),
            },
            result: RecordedResult::Err {
                error: EngineError {
                    code: RefusalCode::AppNotFound,
                    message: "NSWorkspace failed to launch the requested application".into(),
                    candidates: vec![],
                    details: None,
                },
            },
        },
        record(EngineCall::Apps, running),
    ];
    let engine = replay(calls);
    let mut state = MemorySessionState::new();
    let deadline = Deadline::standard().unwrap();
    let error = Verb::Open {
        name: Some(requested.into()),
        window: None,
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap_err();
    assert_eq!(
        error.text(),
        "error app_not_found: no app named \"Txt Edit\"; running: TextEdit, Finder\n"
    );
    assert_eq!(error.details.as_ref().unwrap()["name"], json!("Txt Edit"));
    assert_eq!(
        error.details.as_ref().unwrap()["running"],
        json!(["TextEdit", "Finder"])
    );
    assert_eq!(engine.remaining(), 0);
}
