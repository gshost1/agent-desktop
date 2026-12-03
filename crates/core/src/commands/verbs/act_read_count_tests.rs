use crate::{
    ActionOutcome, ChangeSet, ChangesSince, Deadline, Delivery, Item, MemorySessionState, NodeId,
    RefOwner, RoleWord, SessionState, Settle, TextItem,
};

use super::super::{target_spec::TargetSpec, test_support::*, verb::Verb};

#[test]
fn a_click_with_a_carried_outcome_model_makes_no_read_calls() {
    let app = app(1, "Editor");
    let mut before = observation(&app, vec![control(12, "Save", RoleWord::Button)]).model;
    before.version = 7;
    let mut after = before.clone();
    after.version = 8;
    let engine = counting_engine(&before, &after);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.record_view(&before);
    state.number(&RefOwner {
        app: app.clone(),
        id: NodeId(12),
    });
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Click {
        target: TargetSpec::Ref("e1".into()),
        double: false,
        right: false,
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap();

    assert!(
        reply
            .text()
            .unwrap()
            .starts_with("ok click [e1 button Save]\n")
    );
    assert_eq!(engine.read_counts(), (0, 0));
    assert_eq!(state.cursor(&app), Some(8));
    assert_eq!(state.model(&app, 8), Some(after));
}

#[test]
fn a_targeted_type_with_a_carried_outcome_model_makes_no_read_calls() {
    let app = app(1, "Editor");
    let mut before = observation(&app, vec![control(12, "Email", RoleWord::Textbox)]).model;
    before.version = 7;
    let mut after = before.clone();
    after.version = 8;
    let engine = counting_engine(&before, &after);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.record_view(&before);
    state.number(&RefOwner {
        app: app.clone(),
        id: NodeId(12),
    });
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Type {
        target: Some(TargetSpec::Ref("e1".into())),
        text: "x".into(),
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap();

    assert!(
        reply
            .text()
            .unwrap()
            .starts_with("ok type [e1 textbox Email]\n")
    );
    assert_eq!(engine.read_counts(), (0, 0));
    assert_eq!(state.cursor(&app), Some(8));
    assert_eq!(state.model(&app, 8), Some(after));
}

#[test]
fn an_untargeted_type_with_a_carried_outcome_model_observes_no_reply_view() {
    let app = app(1, "Editor");
    let mut before = observation(&app, vec![control(12, "Email", RoleWord::Textbox)]).model;
    before.version = 7;
    let mut after = before.clone();
    after.version = 8;
    let engine = counting_engine(&before, &after);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.record_view(&before);
    state.number(&RefOwner {
        app: app.clone(),
        id: NodeId(12),
    });
    let deadline = Deadline::standard().unwrap();
    let reply = Verb::Type {
        target: None,
        text: "x".into(),
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap();

    assert!(
        reply
            .text()
            .unwrap()
            .starts_with("ok type in [e1 textbox Email]")
    );
    assert_eq!(engine.read_counts(), (1, 0));
    assert_eq!(state.cursor(&app), Some(8));
    assert_eq!(state.model(&app, 8), Some(after));
}

#[test]
fn a_click_without_a_carried_outcome_model_observes_the_reply_view() {
    let app = app(1, "Editor");
    let mut before = observation(&app, vec![control(12, "Save", RoleWord::Button)]).model;
    before.version = 7;
    let mut after = before.clone();
    after.version = 8;
    let engine = counting_engine_without_models(&before, &after);
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.record_view(&before);
    state.number(&RefOwner {
        app: app.clone(),
        id: NodeId(12),
    });
    let deadline = Deadline::standard().unwrap();
    Verb::Click {
        target: TargetSpec::Ref("e1".into()),
        double: false,
        right: false,
    }
    .execute(&mut context(&engine, &mut state, &deadline))
    .unwrap();

    assert_eq!(engine.read_counts(), (0, 1));
    assert_eq!(state.cursor(&app), Some(8));
}

fn large_model(app: &crate::AppId, version: u64, text: &str) -> crate::AppModel {
    let items = (20..2_030)
        .map(|id| {
            Item::Text(TextItem {
                id: NodeId(id),
                text: text.into(),
            })
        })
        .collect();
    let mut model = observation(app, items).model;
    model.version = version;
    model
}

fn step(from: u64, to: u64, model: Option<crate::AppModel>) -> ActionOutcome {
    ActionOutcome {
        target: NodeId(12),
        delivery: Delivery::Delivered,
        settle: Settle::Quiet { ms: 1 },
        changes: ChangeSet {
            from,
            to,
            records: vec![],
            churn: vec![],
            overflow: false,
        },
        model,
        readback: None,
    }
}

#[test]
fn a_synthesized_reply_diff_over_two_thousand_records_overflows() {
    let app = app(1, "Editor");
    let before = large_model(&app, 7, "before");
    let after = large_model(&app, 9, "after");
    let outcomes = vec![step(7, 8, None), step(8, 9, Some(after.clone()))];
    let mut state = MemorySessionState::new();
    state.set_current_app(&app);
    state.record_view(&before);

    let carried = super::carried_observation(&state, &app, &outcomes, Some(&before)).unwrap();
    let Some(ChangesSince::Changes(changes)) = carried.changes else {
        panic!("expected synthesized changes");
    };
    assert!(changes.overflow);
    assert!(changes.records.is_empty());

    let fallback = super::fallback_changes(&outcomes, Some(&before), Some(&after)).unwrap();
    assert!(fallback.overflow);
    assert!(fallback.records.is_empty());
}
