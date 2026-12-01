use super::LegacyEngine;
use crate::actions::capability::SET_VALUE;
use crate::adapter::minimal_accessibility_node;
use crate::engine::legacy::{app_state::LegacyAppState, fake_adapter::FakeAdapter, model_walk};
use crate::refs::{ref_identity::identity_matches, refs_test_support::HomeGuard};
use crate::tree::state::{SECURE, SECURE_VALUE_MASK};
use crate::wait::deadline::VirtualClock;
use crate::{
    Action, Change, ChangesSince, Deadline, Engine, EngineAction, EngineLocator, Readback,
    RefusalCode, Target, WaitCondition,
};

const PASSWORD: &str = "hunter2-correct-horse";

#[test]
fn a_leaking_adapter_value_is_masked_in_outputs_and_persisted_refs() {
    let _home = HomeGuard::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(8000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let mut root = minimal_accessibility_node("window", "Fixture");
    let mut secure = minimal_accessibility_node("textfield", "Password");
    secure.identity.retained_object = Some("axtok1:secure".into());
    secure.presentation.states = vec![SECURE.into()];
    secure.presentation.available_actions = vec![SET_VALUE.into()];
    root.children.push(secure);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);

    let locator = |name: Option<&str>, text: Option<&str>| EngineLocator::Match {
        name: name.map(str::to_owned),
        text: text.map(str::to_owned),
        role: None,
        within: None,
        nth: None,
        after: None,
    };
    let before = engine.model(&app, None, &deadline).unwrap();
    let id = engine
        .locate(&app, &locator(Some("Password"), None), &deadline)
        .unwrap()[0];
    assert_eq!(model_walk::control(&before, id).unwrap().value, None);
    let value_actions = [
        EngineAction::Fill {
            text: PASSWORD.into(),
        },
        EngineAction::Type {
            text: PASSWORD.into(),
        },
        EngineAction::Select {
            option: PASSWORD.into(),
        },
    ];
    for action in &value_actions {
        assert!(super::readback(&before, id, action).is_none());
    }
    engine.adapter.seams.lock().unwrap().effects.on_action = Some(|adapter| {
        let dispatched = adapter.actions.lock().unwrap();
        assert!(
            matches!(&dispatched.last().unwrap().action, Action::SetValue(value) if value == PASSWORD)
        );
        adapter
            .trees
            .lock()
            .unwrap()
            .get_mut("w-1")
            .unwrap()
            .children[0]
            .identity
            .value = Some(PASSWORD.into());
    });
    let outcome = engine
        .act(
            &app,
            &Target::Id { id },
            &EngineAction::Fill {
                text: PASSWORD.into(),
            },
            &deadline,
        )
        .unwrap();
    assert_eq!(outcome.target, id);
    assert_eq!(
        outcome.readback,
        Some(Readback::Value {
            value: SECURE_VALUE_MASK.into()
        })
    );
    assert!(!serde_json::to_string(&outcome).unwrap().contains(PASSWORD));

    let state_file = LegacyAppState::file(&app).unwrap();
    assert!(
        !std::fs::read_to_string(state_file.path())
            .unwrap()
            .contains(PASSWORD)
    );
    let saved = LegacyAppState::load(&state_file).unwrap();
    let mut entry = saved.entry(id).unwrap().clone();
    assert_eq!(entry.identity.value.as_deref(), Some(SECURE_VALUE_MASK));
    assert_eq!(
        entry.identity.retained_object.as_deref(),
        Some("axtok1:secure")
    );
    entry.identity.retained_object = None;
    assert!(identity_matches(
        &entry,
        Some("Password"),
        Some(PASSWORD),
        None,
        None
    ));

    let model = engine.model(&app, None, &deadline).unwrap();
    for action in &value_actions {
        assert_eq!(
            super::readback(&model, id, action),
            Some(Readback::Value {
                value: SECURE_VALUE_MASK.into()
            })
        );
    }
    assert_eq!(
        model_walk::control(&model, id).unwrap().value.as_deref(),
        Some(SECURE_VALUE_MASK)
    );
    assert!(!serde_json::to_string(&model).unwrap().contains(PASSWORD));
    let changes = engine
        .changes_since(&app, before.version, &deadline)
        .unwrap();
    assert!(!serde_json::to_string(&changes).unwrap().contains(PASSWORD));
    let ChangesSince::Changes(changes) = changes else {
        panic!("expected a changeset")
    };
    assert!(changes.records.iter().any(|change| matches!(change, Change::Value { id: changed, new: Some(value), .. } if *changed == id && value == SECURE_VALUE_MASK)));

    assert!(
        engine
            .search(&app, PASSWORD, None, &deadline)
            .unwrap()
            .is_empty()
    );
    let hits = engine
        .search(&app, SECURE_VALUE_MASK, None, &deadline)
        .unwrap();
    assert_eq!(hits[0].id, Some(id));
    assert!(!serde_json::to_string(&hits).unwrap().contains(PASSWORD));
    let read = engine.read(&app, Some(id), &deadline).unwrap();
    assert!(read.contains(SECURE_VALUE_MASK));
    assert!(!read.contains(PASSWORD));
    let wait = |text: &str| {
        engine
            .wait(
                &app,
                &WaitCondition::Text { text: text.into() },
                &Deadline::after(250).unwrap(),
            )
            .unwrap()
            .met
    };
    assert!(!wait(PASSWORD));
    assert!(wait(SECURE_VALUE_MASK));
    assert_eq!(
        engine
            .locate(&app, &locator(None, Some(PASSWORD)), &deadline)
            .unwrap_err()
            .code,
        RefusalCode::LocateNotFound
    );
    assert_eq!(
        engine
            .locate(&app, &locator(None, Some(SECURE_VALUE_MASK)), &deadline)
            .unwrap(),
        [id]
    );

    let selection = EngineAction::SelectText {
        text: PASSWORD.into(),
        before: None,
        after: None,
    };
    let refused = engine
        .act(&app, &Target::Id { id }, &selection, &deadline)
        .unwrap_err();
    assert_eq!(refused.code, RefusalCode::ActionNotSupported);
    assert!(!serde_json::to_string(&refused).unwrap().contains(PASSWORD));
    assert!(engine.adapter.seams.lock().unwrap().selections.is_empty());
}
