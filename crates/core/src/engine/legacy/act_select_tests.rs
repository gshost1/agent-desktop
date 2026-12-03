use super::LegacyEngine;
use crate::adapter::minimal_accessibility_node;
use crate::engine::legacy::fake_adapter::FakeAdapter;
use crate::engine::legacy::legacy_home::LegacyHome;
use crate::wait::deadline::VirtualClock;
use crate::{
    Action, AppId, Deadline, Engine, EngineAction, EngineLocator, NodeId, RefusalCode, Target,
};

fn fixture() -> (LegacyEngine<FakeAdapter>, AppId, Deadline) {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    (engine, app, deadline)
}

fn sized_select(
    engine: &LegacyEngine<FakeAdapter>,
    app: &AppId,
    deadline: &Deadline,
    options: Vec<&str>,
) -> NodeId {
    {
        let mut trees = engine.adapter.trees.lock().unwrap();
        let node = &mut trees.get_mut("w-1").unwrap().children[0].children[1];
        *node = minimal_accessibility_node("combobox", "Size");
        node.identity.retained_object = Some("axtok1:size".into());
        node.presentation.available_actions = vec![crate::actions::capability::SELECT.into()];
        node.children = options
            .into_iter()
            .map(|option| minimal_accessibility_node("option", option))
            .collect();
    }
    engine
        .locate(
            app,
            &EngineLocator::Match {
                name: Some("Size".into()),
                role: None,
                text: None,
                within: None,
                nth: None,
                after: None,
            },
            deadline,
        )
        .unwrap()[0]
}

#[test]
fn select_refuses_a_missing_or_duplicated_option_before_dispatch() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    for (options, requested, code, detail, count) in [
        (
            vec!["S", "M", "L"],
            "XL",
            RefusalCode::OptionUnavailable,
            "options",
            3,
        ),
        (
            vec!["S", "M", "M"],
            "M",
            RefusalCode::OptionAmbiguous,
            "matches",
            2,
        ),
        (
            vec!["S", "M", "M/L"],
            "M",
            RefusalCode::OptionAmbiguous,
            "matches",
            2,
        ),
    ] {
        let (engine, app, deadline) = fixture();
        let id = sized_select(&engine, &app, &deadline, options.clone());
        let error = engine
            .act(
                &app,
                &Target::Id { id },
                &EngineAction::Select {
                    option: requested.into(),
                },
                &deadline,
            )
            .unwrap_err();
        assert_eq!(error.code, code);
        let details = error.details.unwrap();
        assert_eq!(details["option"], requested);
        assert_eq!(details[detail].as_array().unwrap().len(), count);
        assert_eq!(details["node_id"], id.0);
        assert_eq!(details["operation"], "select");
        assert!(engine.adapter.actions.lock().unwrap().is_empty());
    }
}

#[test]
fn select_dispatches_the_one_matching_option() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let id = sized_select(&engine, &app, &deadline, vec!["S", "M", "L"]);
    let outcome = engine
        .act(
            &app,
            &Target::Id { id },
            &EngineAction::Select { option: "M".into() },
            &deadline,
        )
        .unwrap();
    assert_eq!(outcome.target, id);
    let actions = engine.adapter.actions.lock().unwrap();
    assert!(matches!(&actions[0].action, Action::Select(option) if option == "M"));
}
