use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, tree},
    legacy_engine::LegacyEngine,
    legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{Deadline, Engine, EngineLocator, RefusalCode};

#[test]
fn a_complete_search_and_read_carry_no_truncation() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(600).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let found = engine.search(&app, "Other", None, &deadline).unwrap();
    assert!(!found.hits.is_empty());
    assert_eq!(found.truncated, None);
    assert_eq!(engine.read(&app, None, &deadline).unwrap().truncated, None);
}

#[test]
fn a_scoped_read_missing_inside_a_truncated_read_is_unknown_not_stale() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(600).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let id = engine
        .locate(
            &app,
            &EngineLocator::Match {
                name: Some("Run".into()),
                role: None,
                text: None,
                within: None,
                nth: None,
                after: None,
            },
            &deadline,
        )
        .unwrap()[0];
    let mut partial = tree("Ready", "axtok1:run");
    let group = &mut partial.children[0];
    group.children.remove(1);
    group.children_count = Some(3);
    group.subtree_truncated = true;
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), partial);

    let error = engine.read(&app, Some(id), &deadline).unwrap_err();

    assert_eq!(error.code, RefusalCode::Timeout);
}
