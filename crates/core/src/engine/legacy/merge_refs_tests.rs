use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, button, tree},
    legacy_engine::LegacyEngine,
    legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{AppId, Deadline, Engine, EngineLocator};

fn fixture() -> (LegacyEngine<FakeAdapter>, AppId, Deadline) {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    (engine, app, deadline)
}

fn two_button_window() -> crate::AccessibilityNode {
    let mut root = tree("Ready", "axtok1:run");
    let mut later = button("axtok1:later");
    later.identity.name = Some("Later".into());
    root.children[0].children.push(later);
    root
}

fn named(name: &str) -> EngineLocator {
    EngineLocator::Match {
        name: Some(name.into()),
        role: None,
        text: None,
        within: None,
        nth: None,
        after: None,
    }
}

fn later_token(
    engine: &LegacyEngine<FakeAdapter>,
    app: &AppId,
    deadline: Deadline,
    id: crate::NodeId,
) -> Option<String> {
    engine
        .with_state(app, deadline, |_, state, _| {
            Ok(state
                .entry(id)
                .and_then(|entry| entry.identity.retained_object.clone()))
        })
        .unwrap()
}

#[test]
fn an_incomplete_window_read_preserves_refs_it_did_not_disprove() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), two_button_window());
    let later = engine.locate(&app, &named("Later"), &deadline).unwrap()[0];
    assert_eq!(
        later_token(&engine, &app, deadline, later).as_deref(),
        Some("axtok1:later")
    );
    let mut partial = two_button_window();
    let group = &mut partial.children[0];
    group.children.pop();
    group.children_count = Some(3);
    group.subtree_truncated = true;
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), partial);

    let model = engine.model(&app, None, &deadline).unwrap();

    assert!(model.truncated.is_some());
    assert_eq!(
        later_token(&engine, &app, deadline, later).as_deref(),
        Some("axtok1:later")
    );
    let mut complete_without_later = two_button_window();
    complete_without_later.children[0].children.pop();
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), complete_without_later);
    let model = engine.model(&app, None, &deadline).unwrap();
    assert!(model.truncated.is_none());
    assert_eq!(later_token(&engine, &app, deadline, later), None);
}
