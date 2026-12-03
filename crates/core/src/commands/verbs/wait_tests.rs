use crate::{
    Block, BlockKind, Change, ChangeSet, ChangesSince, Deadline, EngineCall, MemorySessionState,
    NodeId, RoleWord, SessionState, WaitCondition, WaitOutcome, WindowKind, WindowModel,
};

use super::super::{test_support::*, verb::Verb, wait_spec::WaitSpec};

fn outcome(met: bool, overflow: bool) -> WaitOutcome {
    WaitOutcome {
        met,
        version: 9,
        elapsed_ms: 150,
        changes: ChangeSet {
            from: 7,
            to: 9,
            records: Vec::new(),
            churn: Vec::new(),
            overflow,
        },
        model: None,
    }
}

fn wait_call(app: &crate::AppId, outcome: &WaitOutcome) -> crate::RecordedCall {
    record(
        EngineCall::Wait {
            app: app.clone(),
            condition: WaitCondition::Text {
                text: "Saved".into(),
            },
        },
        outcome,
    )
}

fn observed_wait(
    app: &crate::AppId,
    outcome: &WaitOutcome,
    mut model: crate::AppModel,
) -> crate::RecordedCall {
    model.version = outcome.version;
    record(
        EngineCall::Observe {
            app: app.clone(),
            window: None,
            since: Some(7),
        },
        crate::Observation {
            model,
            changes: Some(ChangesSince::Changes(outcome.changes.clone())),
        },
    )
}

#[test]
fn a_met_wait_moves_the_cursor_to_its_outcome_version() {
    let app = app(1, "Editor");
    let outcome = outcome(true, false);
    let engine = replay(vec![
        wait_call(&app, &outcome),
        observed_wait(&app, &outcome, observation(&app, vec![]).model),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.seed_cursor(&app, 7);
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    Verb::Wait(WaitSpec::Text("Saved".into()))
        .execute(&mut ctx)
        .unwrap();
    assert_eq!(ctx.session.cursor(&app), Some(9));
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn a_timed_out_wait_moves_the_cursor_to_its_outcome_version() {
    let app = app(1, "Editor");
    let outcome = outcome(false, false);
    let engine = replay(vec![
        wait_call(&app, &outcome),
        observed_wait(&app, &outcome, observation(&app, vec![]).model),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.seed_cursor(&app, 7);
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    let error = Verb::Wait(WaitSpec::Text("Saved".into()))
        .execute(&mut ctx)
        .unwrap_err();
    assert_eq!(error.code, "wait_timeout");
    assert_eq!(ctx.session.cursor(&app), Some(9));
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn an_overflowing_wait_change_set_prints_the_full_view() {
    let app = app(1, "Editor");
    let outcome = outcome(true, true);
    let mut model = observation(&app, vec![control(12, "Save", RoleWord::Button)]).model;
    model.version = 9;
    let engine = replay(vec![
        wait_call(&app, &outcome),
        observed_wait(&app, &outcome, model),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.seed_cursor(&app, 7);
    let deadline = Deadline::standard().unwrap();
    let mut ctx = context(&engine, &mut state, &deadline);
    let reply = Verb::Wait(WaitSpec::Text("Saved".into()))
        .execute(&mut ctx)
        .unwrap();
    let text = reply.text().unwrap();
    assert!(
        text.starts_with("ok wait --text \"Saved\"\ntoo many changes: full view\napp \"Editor\" window \"Window\"\n"),
        "{text}"
    );
    assert!(text.contains("[e1 button Save]"), "{text}");
    assert!(!text.contains("no visible page change"), "{text}");
    assert_eq!(ctx.session.cursor(&app), Some(9));
    assert_eq!(engine.remaining(), 0);
}

fn replacement_wait() -> (
    crate::AppId,
    WaitOutcome,
    crate::Observation,
    crate::Observation,
) {
    let app = app(1, "Editor");
    let mut before = observation(&app, vec![control(23, "Follow", RoleWord::Button)]);
    before.model.version = 7;
    let mut after = observation(&app, vec![control(23, "Following", RoleWord::Button)]);
    after.model.version = 8;
    let mut outcome = outcome(true, false);
    outcome.version = 8;
    outcome.changes = ChangeSet {
        from: 7,
        to: 8,
        records: vec![Change::Replaced {
            id: NodeId(23),
            item: control(23, "Following", RoleWord::Button),
        }],
        churn: vec![],
        overflow: false,
    };
    (app, outcome, before, after)
}

fn wait_with_replacement() -> (String, crate::MemorySessionState, crate::ReplayEngine) {
    let (app, outcome, before, after) = replacement_wait();
    let engine = replay(vec![
        wait_call(&app, &outcome),
        observed_wait(&app, &outcome, after.model.clone()),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.record_view(&before.model);
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Wait(WaitSpec::Text("Saved".into()))
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap();
    (reply.text().unwrap().into_owned(), state, engine)
}

#[test]
fn a_wait_delta_uses_the_cached_starting_model_for_old_sides() {
    let (text, state, engine) = wait_with_replacement();
    assert!(
        text.contains("~ [e1 button Following] was [e1 button Follow]"),
        "{text}"
    );
    assert!(!text.contains("page changed: full view"), "{text}");
    assert_eq!(state.cursor(&app(1, "Editor")), Some(8));
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn a_wait_that_starts_after_the_last_view_without_its_model_falls_back() {
    let (app, mut outcome, _before, mut after) = replacement_wait();
    let mut last_seen = observation(&app, vec![control(23, "Follow", RoleWord::Button)]);
    last_seen.model.version = 1;
    outcome.version = 6;
    outcome.changes.from = 5;
    outcome.changes.to = 6;
    after.model.version = 6;
    let engine = replay(vec![
        wait_call(&app, &outcome),
        record(
            EngineCall::Observe {
                app: app.clone(),
                window: None,
                since: Some(5),
            },
            after,
        ),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.record_view(&last_seen.model);
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Wait(WaitSpec::Text("Saved".into()))
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap();
    let text = reply.text().unwrap();
    assert!(text.contains("page changed: full view\n"), "{text}");
    assert!(text.contains("app \"Editor\" window \"Window\""), "{text}");
    assert!(text.contains("[e1 button Following]"), "{text}");
    assert!(!text.contains("~ [e1 button Following]"), "{text}");
    assert_eq!(state.cursor(&app), Some(6));
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn a_wait_delta_prints_opened_and_closed_records_first() {
    let app = app(1, "Editor");
    let mut outcome = outcome(true, false);
    outcome.changes.records = vec![
        Change::WindowOpened {
            window: WindowModel {
                id: NodeId(50),
                kind: WindowKind::Sheet,
                title: "Save".into(),
                on_screen: true,
                body: Block {
                    id: NodeId(51),
                    kind: BlockKind::Group,
                    label: None,
                    items: vec![control(52, "Save", RoleWord::Button)],
                    rows_below: None,
                },
            },
        },
        Change::MenuClosed { id: NodeId(60) },
        Change::Text {
            id: NodeId(20),
            old: "3 items".into(),
            new: "4 items".into(),
        },
    ];
    let mut model = observation(&app, vec![control(12, "Open", RoleWord::Button)]).model;
    model.version = 9;
    let engine = replay(vec![
        wait_call(&app, &outcome),
        observed_wait(&app, &outcome, model),
    ]);
    let mut before = observation(&app, vec![]);
    before.model.version = 7;
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.record_view(&before.model);
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Wait(WaitSpec::Text("Saved".into()))
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap();
    let text = reply.text().unwrap();
    let opened = text.find("opened sheet \"Save\":").unwrap();
    let closed = text.find("closed menu\n").unwrap();
    let text_change = text.find("~ \"3 items\" -> \"4 items\"").unwrap();
    assert!(opened < closed && closed < text_change, "{text}");
    assert!(text.contains("[e1 button Save]"), "{text}");
    assert!(!text.contains("page changed: full view\n"), "{text}");
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn wait_observes_atomically_without_printing_post_wait_records() {
    let app = app(1, "Editor");
    let mut before = observation(&app, vec![control(23, "Follow", RoleWord::Button)]);
    before.model.version = 7;
    let mut outcome = outcome(true, false);
    outcome.version = 8;
    outcome.changes.to = 8;
    let mut after = observation(&app, vec![control(23, "Following", RoleWord::Button)]);
    after.model.version = 9;
    after.changes = Some(ChangesSince::Changes(ChangeSet {
        from: 7,
        to: 9,
        records: vec![Change::Replaced {
            id: NodeId(23),
            item: control(23, "Following", RoleWord::Button),
        }],
        churn: vec![],
        overflow: false,
    }));
    let engine = replay(vec![
        wait_call(&app, &outcome),
        record(
            EngineCall::Observe {
                app: app.clone(),
                window: None,
                since: Some(7),
            },
            after,
        ),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.record_view(&before.model);
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Wait(WaitSpec::Text("Saved".into()))
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap();
    let text = reply.text().unwrap();
    assert_eq!(text, "ok wait --text \"Saved\"\n");
    assert!(!text.contains("Following"), "{text}");
    assert_eq!(state.cursor(&app), Some(8));
    assert_eq!(state.model(&app, 8).map(|model| model.version), Some(8));
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn a_wait_renders_only_the_outcome_range_from_the_version_where_it_began() {
    let app = app(1, "Editor");
    let mut before = observation(
        &app,
        vec![crate::Item::Text(crate::TextItem {
            id: NodeId(20),
            text: "before wait".into(),
        })],
    );
    before.model.version = 8;
    let mut outcome = outcome(true, false);
    outcome.version = 9;
    outcome.changes = ChangeSet {
        from: 8,
        to: 9,
        records: vec![Change::Text {
            id: NodeId(20),
            old: "before wait".into(),
            new: "during wait".into(),
        }],
        churn: vec![],
        overflow: false,
    };
    let mut after = observation(
        &app,
        vec![crate::Item::Text(crate::TextItem {
            id: NodeId(20),
            text: "after wait".into(),
        })],
    );
    after.model.version = 10;
    after.changes = Some(ChangesSince::Changes(ChangeSet {
        from: 8,
        to: 10,
        records: vec![
            Change::Text {
                id: NodeId(20),
                old: "before wait".into(),
                new: "during wait".into(),
            },
            Change::Text {
                id: NodeId(21),
                old: "settled".into(),
                new: "after wait".into(),
            },
        ],
        churn: vec![],
        overflow: false,
    }));
    let engine = replay(vec![
        wait_call(&app, &outcome),
        record(
            EngineCall::Observe {
                app: app.clone(),
                window: None,
                since: Some(8),
            },
            after,
        ),
    ]);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.record_view(&before.model);
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Wait(WaitSpec::Text("Saved".into()))
        .execute(&mut context(&engine, &mut state, &deadline))
        .unwrap();
    let text = reply.text().unwrap();
    assert!(
        text.contains("~ \"before wait\" -> \"during wait\""),
        "{text}"
    );
    assert!(!text.contains("after wait"), "{text}");
    assert_eq!(state.cursor(&app), Some(9));
    let stored = state.model(&app, 9).unwrap();
    assert_eq!(stored.version, 9);
    let crate::Item::Text(item) = &stored.windows[0].body.items[0] else {
        panic!("the outcome model keeps its text item");
    };
    assert_eq!(item.text, "during wait");
    assert_eq!(engine.remaining(), 0);
}
