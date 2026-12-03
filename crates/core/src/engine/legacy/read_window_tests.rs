use super::super::{
    fake_adapter::{FakeAdapter, tree},
    legacy_engine::LegacyEngine,
    locate,
    model_walk::{self, ModelNode},
};
use crate::adapter::minimal_accessibility_node as node;
use crate::engine::legacy::legacy_home::LegacyHome;
use crate::{
    AdapterError, AppModel, Change, ChangesSince, Deadline, Engine, NodeId, SnapshotSurface,
    WaitCondition,
};

#[test]
fn changing_the_window_title_preserves_the_window_body_and_control_keys() {
    let _home = LegacyHome::new();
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
    let _home = LegacyHome::new();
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

#[test]
fn observing_a_located_root_reads_its_subtree_not_the_whole_window() {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let mut renamed = tree("Ready", "axtok1:run");
    renamed.children[0].children[1].identity.name = Some("Old root".into());
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), renamed);
    let before = engine.model(&app, None, &deadline).unwrap();
    let root = locate::resolve(
        &before,
        &Default::default(),
        &crate::Target::Locate {
            locator: crate::EngineLocator::Match {
                name: Some("Old root".into()),
                role: Some("button".into()),
                text: None,
                within: None,
                nth: None,
                after: None,
            },
        },
    )
    .unwrap();
    let reads_before = engine.adapter.reads.lock().unwrap().clone();

    let observed = engine.observe(&app, Some(root), None, &deadline).unwrap();

    assert_eq!(
        engine.adapter.reads.lock().unwrap().as_slice(),
        reads_before.as_slice(),
        "a whole-window read would append to the fake adapter read log"
    );
    assert!(
        model_walk::control(&observed.model, root).is_some(),
        "the located root must keep its engine id"
    );
    let window = observed
        .model
        .windows
        .iter()
        .find(|window| window.id == before.windows[0].id)
        .unwrap();
    let mut names = Vec::new();
    model_walk::visit(&observed.model, |owner, _, node| {
        if owner == Some(window.id)
            && let model_walk::ModelNode::Control(control) = node
        {
            names.push(control.name.as_str());
        }
    });
    assert!(names.contains(&"Run"), "{names:?}");
    assert!(!names.contains(&"Old root"), "{names:?}");
}

#[test]
fn observing_a_root_does_not_commit_the_scoped_projection_to_window_history() {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let before = engine.model(&app, None, &deadline).unwrap();
    let root = locate::resolve(
        &before,
        &Default::default(),
        &crate::Target::Locate {
            locator: crate::EngineLocator::Match {
                name: Some("Run".into()),
                role: Some("button".into()),
                text: None,
                within: None,
                nth: None,
                after: None,
            },
        },
    )
    .unwrap();

    let observed = engine
        .observe(&app, Some(root), Some(before.version), &deadline)
        .unwrap();

    let latest = engine
        .with_state(&app, deadline, |_, state, _| {
            Ok(state.history.latest().cloned())
        })
        .unwrap();
    assert_eq!(latest.as_ref(), Some(&before));
    let Some(ChangesSince::Changes(changes)) = observed.changes else {
        panic!("root observation must retain window history");
    };
    assert!(changes.records.is_empty(), "{:?}", changes.records);
}

#[test]
fn menubar_read_failure_keeps_the_previous_menu_and_allows_window_reads() {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let mut menu = node("menubar", "Menu bar");
    menu.children.push(node("menuitem", "File"));
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .menubar
        .error = Some(AdapterError::internal("menu busy"));
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("menubar".into(), menu);

    let without_menu = engine.model(&app, None, &deadline).unwrap();
    assert!(without_menu.menubar.is_none());
    assert_eq!(without_menu.windows.len(), 2);

    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .menubar
        .error = None;
    let with_menu = engine.model(&app, None, &deadline).unwrap();
    assert!(with_menu.menubar.is_some());
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .menubar
        .error = Some(AdapterError::internal("menu busy again"));
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), tree("Updated", "axtok1:run"));

    assert!(
        engine
            .wait(
                &app,
                &WaitCondition::Text {
                    text: "Updated".into()
                },
                &deadline
            )
            .unwrap()
            .met
    );
    let after = engine.model(&app, None, &deadline).unwrap();
    assert_eq!(after.menubar, with_menu.menubar);
    assert!(after.version > with_menu.version);

    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .menubar
        .error = Some(AdapterError::surface_absent(
        SnapshotSurface::Menubar,
        "no menu",
    ));
    assert!(
        engine
            .model(&app, None, &deadline)
            .unwrap()
            .menubar
            .is_none()
    );
}

#[test]
fn a_menubar_read_is_capped_so_state_can_still_be_saved() {
    let _home = LegacyHome::new();
    let _clock = crate::wait::deadline::VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let mut menubar = node("menubar", "Menu bar");
    menubar.children.push(node("menuitem", "File"));
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("menubar".into(), menubar);

    engine.model(&app, None, &deadline).unwrap();

    let seams = engine.adapter.seams.lock().unwrap();
    assert!(!seams.effects.reads.menubar.budgets.is_empty());
    assert!(
        seams
            .effects
            .reads
            .menubar
            .budgets
            .iter()
            .all(|budget| *budget <= 400)
    );
}

#[test]
fn an_ordinary_read_cut_inside_a_table_returns_a_truncated_partial_model() {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let mut root = tree("Ready", "axtok1:run");
    let mut table = node("table", "Files");
    table.children_count = Some(1);
    table.subtree_truncated = true;
    root.children[0].children.push(table);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);

    let model = engine.model(&app, None, &deadline).unwrap();

    assert!(model.truncated.is_some());
    assert!(
        model.windows[0]
            .body
            .items
            .iter()
            .any(|item| format!("{item:?}").contains("Run"))
    );
}
