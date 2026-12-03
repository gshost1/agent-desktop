use crate::{
    Anchor, Deadline, EngineCall, EngineError, EngineLocator, MemorySessionState, NodeId,
    RecordedCall, RecordedResult, RefusalCode, RoleWord, SessionState, Target,
};

use super::{node_id, node_in};
use crate::commands::verbs::{
    snap_options::SnapOptions, target_spec::TargetSpec, test_support::*, verb::Verb,
};

fn save(within: Option<Anchor>, nth: Option<u32>) -> EngineLocator {
    EngineLocator::Match {
        name: Some("Save".into()),
        role: None,
        text: None,
        within,
        nth,
        after: None,
    }
}

fn save_spec() -> TargetSpec {
    TargetSpec::Name {
        name: "Save".into(),
        role: None,
        qualifier: None,
    }
}

fn locate(locator: EngineLocator, ids: Vec<u64>) -> RecordedCall {
    record(
        EngineCall::Locate {
            app: app(1, "Editor"),
            locator,
        },
        ids.into_iter().map(NodeId).collect::<Vec<_>>(),
    )
}

#[test]
fn a_snap_root_with_a_chosen_window_is_looked_for_only_inside_that_window() {
    let app = app(1, "Editor");
    let engine = replay(vec![
        windows(&app),
        locate(save(Some(Anchor::Id { id: NodeId(10) }), None), vec![12]),
        observed(
            &app,
            Some(NodeId(12)),
            vec![control(12, "Save", RoleWord::Button)],
        ),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    let options = SnapOptions {
        window: Some(1),
        root: Some(save_spec()),
        ..SnapOptions::default()
    };
    Verb::Snap(options).execute(&mut ctx).unwrap();
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn an_empty_answer_is_not_found_and_several_with_nth_is_an_engine_fault() {
    let app = app(1, "Editor");
    let engine = replay(vec![
        locate(save(None, None), vec![]),
        locate(save(None, Some(2)), vec![12, 13]),
    ]);
    let mut state = MemorySessionState::new();
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    let target = |nth| Target::Locate {
        locator: save(None, nth),
    };
    let missing = node_id(&mut ctx, &app, target(None)).unwrap_err();
    assert_eq!(missing.code, "locate_not_found");
    assert!(missing.message.contains("\"Save\""), "{}", missing.message);
    let fault = node_id(&mut ctx, &app, target(Some(2))).unwrap_err();
    assert_eq!(fault.code, "internal");
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn menu_paths_and_bare_blocks_are_refused_without_asking_the_engine() {
    let app = app(1, "Editor");
    let engine = replay(vec![]);
    let mut state = MemorySessionState::new();
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    let menu = Target::Locate {
        locator: EngineLocator::MenuPath {
            segments: vec!["File".into()],
        },
    };
    let block = Target::Block {
        label: "Files".into(),
    };
    for target in [menu, block] {
        let error = node_in(&mut ctx, &app, target, Some(NodeId(10))).unwrap_err();
        assert_eq!(error.code, "target_kind");
    }
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn check_by_name_stops_before_reading_the_model_when_locate_refuses() {
    let app = app(1, "Editor");
    let engine = replay(vec![
        RecordedCall {
            call: EngineCall::Locate {
                app: app.clone(),
                locator: save(None, None),
            },
            result: RecordedResult::Err {
                error: EngineError {
                    code: RefusalCode::LocateNotFound,
                    message: "no control matches \"Save\"".into(),
                    candidates: vec![NodeId(14)],
                    details: None,
                },
            },
        },
        record(
            EngineCall::Model {
                app: app.clone(),
                window: None,
            },
            observation(
                &app,
                vec![control(14, "Save draft", crate::RoleWord::Button)],
            )
            .model,
        ),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    let error = Verb::Check(save_spec()).execute(&mut ctx).unwrap_err();
    assert_eq!(error.code, "locate_not_found");
    assert_eq!(
        error.details.unwrap()["candidates"],
        serde_json::json!(["e1"])
    );
    assert_eq!(engine.remaining(), 0);
}
