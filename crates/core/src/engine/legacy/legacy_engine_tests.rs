use super::super::{fake_adapter::FakeAdapter, model_walk};
use super::*;
use crate::engine::legacy::legacy_home::LegacyHome;
use crate::{Engine, EngineAction, NodeId, PointerButton, Target};

#[test]
fn engine_holds_the_app_lock_for_the_entire_state_operation() {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let lock = engine.state.for_app(&app).unwrap();
    let other = AppId {
        started_ms: app.started_ms + 1,
        ..app.clone()
    };
    let other_lock = engine.state.for_app(&other).unwrap();
    engine
        .with_state(&app, deadline, |_, _, _| {
            assert!(lock.try_lock().is_err());
            assert!(other_lock.try_lock().is_ok());
            Ok(())
        })
        .unwrap();
    assert!(lock.try_lock().is_ok());
}

#[test]
fn inventory_uses_the_adapter_timestamp_and_refuses_a_missing_process() {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    assert_eq!(app.started_ms, 1_700_000_000_345);
    *engine.adapter.started_ms.lock().unwrap() = None;
    assert_eq!(
        engine.apps(&deadline).unwrap_err().code,
        RefusalCode::AppNotFound
    );
    assert_eq!(
        engine.model(&app, None, &deadline).unwrap_err().code,
        RefusalCode::AppNotFound
    );
}

#[test]
fn reusing_a_pid_creates_separate_state_and_refuses_the_old_app_and_node_ids() {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let old_app = engine.apps(&deadline).unwrap().remove(0);
    let first = engine.model(&old_app, None, &deadline).unwrap();
    let target = Target::Id {
        id: button_id(&first),
    };
    let click = EngineAction::Click {
        count: 1,
        button: PointerButton::Left,
    };
    let directory = engine.state_directory().unwrap();
    let old_file = state_root::app_file(&directory, &old_app);
    let old_bytes = std::fs::read(old_file.path()).unwrap();

    *engine.adapter.started_ms.lock().unwrap() = Some(old_app.started_ms + 1);
    assert_eq!(
        engine
            .act(&old_app, &target, &click, &deadline)
            .unwrap_err()
            .code,
        RefusalCode::AppNotFound
    );
    let new_app = engine.apps(&deadline).unwrap().remove(0);
    assert_eq!(old_app.pid, new_app.pid);
    assert_eq!(new_app.started_ms, old_app.started_ms + 1);
    let new = engine.model(&new_app, None, &deadline).unwrap();
    assert_eq!(new.app, new_app);
    assert_eq!(new.version, 1);
    assert_ne!(button_id(&first), button_id(&new));
    assert_eq!(
        engine
            .act(&new_app, &target, &click, &deadline)
            .unwrap_err()
            .code,
        RefusalCode::StaleRef
    );
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
    let new_file = state_root::app_file(&directory, &new_app);
    assert_ne!(new_file.path(), old_file.path());
    assert!(new_file.path().is_file());
    assert_eq!(std::fs::read(old_file.path()).unwrap(), old_bytes);
}

fn button_id(model: &crate::AppModel) -> NodeId {
    let mut id = None;
    model_walk::visit(model, |_, _, node| {
        if let model_walk::ModelNode::Control(control) = node {
            id = Some(control.id);
        }
    });
    id.unwrap()
}
