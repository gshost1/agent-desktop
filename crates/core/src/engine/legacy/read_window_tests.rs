use super::super::{
    fake_adapter::{FakeAdapter, tree},
    legacy_engine::LegacyEngine,
    model_walk::{self, ModelNode},
};
use crate::refs::refs_test_support::HomeGuard;
use crate::{AppModel, Change, ChangesSince, Deadline, Engine, NodeId};

#[test]
fn changing_the_window_title_preserves_the_window_body_and_control_keys() {
    let _home = HomeGuard::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let before = engine.model(&app, None, &deadline).unwrap();
    let id = before.windows[0].id;
    let title = "Renamed / #:";
    engine.adapter.windows.lock().unwrap()[0].title = title.into();

    let observation = engine
        .observe(&app, Some(id), Some(before.version), &deadline)
        .unwrap();
    let window = &observation.model.windows[0];
    assert_eq!(window.id, id);
    assert_eq!(window.body, before.windows[0].body);
    assert_eq!(window.title, title);
    let Some(ChangesSince::Changes(changes)) = observation.changes else {
        panic!("expected retained history");
    };
    assert!(matches!(
        changes.records.as_slice(),
        [Change::Title { window, old, new }] if *window == id && old == "Main" && new == title
    ));
}

#[test]
fn reads_age_removed_paths_only_in_the_refreshed_window() {
    let _home = HomeGuard::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let replace_text = |key: &str, text: &str| {
        let mut root = tree(text, &format!("axtok1:{key}"));
        root.children[0].children[0].identity.retained_object = None;
        engine
            .adapter
            .trees
            .lock()
            .unwrap()
            .insert(key.into(), root);
    };
    replace_text("w-1", "Old main");
    replace_text("w-2", "Old extra");
    let initial = engine.model(&app, None, &deadline).unwrap();
    let main = initial.windows[0].id;
    let extra = initial.windows[1].id;
    let both = engine.model(&app, Some(extra), &deadline).unwrap();
    let old_main = text_id(&both, "Old main");
    let old_extra = text_id(&both, "Old extra");
    let knows = |id| {
        engine
            .with_state(&app, deadline, |_, state, _| Ok(state.table.knows(id)))
            .unwrap()
    };

    replace_text("w-2", "New extra");
    let current = engine.model(&app, Some(extra), &deadline).unwrap();
    let new_extra = text_id(&current, "New extra");
    assert!(knows(old_extra));
    for index in 0..12 {
        let label = format!("Main read {index}");
        replace_text("w-1", &label);
        let current = engine.model(&app, Some(main), &deadline).unwrap();
        assert!(knows(text_id(&current, &label)));
    }
    assert!(!knows(old_main));
    assert!(knows(old_extra));
    assert!(knows(new_extra));

    for _ in 1..super::MAX_STALE_READS {
        engine.model(&app, Some(extra), &deadline).unwrap();
    }
    assert!(knows(old_extra));
    replace_text("w-2", "Old extra");
    let current = engine.model(&app, Some(extra), &deadline).unwrap();
    assert_eq!(text_id(&current, "Old extra"), old_extra);
    assert!(knows(old_extra));
}

fn text_id(model: &AppModel, label: &str) -> NodeId {
    let mut result = None;
    model_walk::visit(model, |_, _, node| {
        if let ModelNode::Text(text) = node
            && text.text == label
        {
            result = Some(text.id);
        }
    });
    result.unwrap()
}
