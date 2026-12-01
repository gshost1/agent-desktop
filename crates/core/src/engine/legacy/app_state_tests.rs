use super::{LegacyAppState, MAX_STATE_BYTES};
use crate::engine::legacy::fake_adapter::FakeAdapter;
use crate::engine::legacy::legacy_home::LegacyHome;
use crate::engine::legacy::state_root;
use crate::{
    AppId, AppModel, Deadline, Engine, LegacyEngine, NodeId, RefusalCode, Target, Truncation,
    WaitCondition,
};

fn model(app: &AppId, version: u64, bytes: usize) -> AppModel {
    AppModel {
        app: app.clone(),
        version,
        windows: Vec::new(),
        menubar: None,
        focused: None,
        truncated: Some(Truncation {
            nodes_read: 0,
            reason: "A".repeat(bytes),
        }),
    }
}

#[test]
fn corrupt_and_oversized_state_resets_and_makes_old_ids_stale() {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let file = state_root::app_file(&engine.state_directory().unwrap(), &app);
    for bytes in [vec![b'{'], vec![b' '; MAX_STATE_BYTES as usize + 1]] {
        let old = engine.model(&app, None, &deadline).unwrap().windows[0].id;
        file.write(&bytes).unwrap();
        let new = engine.model(&app, None, &deadline).unwrap().windows[0].id;
        assert_ne!(old, new);
        assert_eq!(
            engine
                .wait(
                    &app,
                    &WaitCondition::Gone {
                        target: Target::Id { id: old }
                    },
                    &deadline
                )
                .unwrap_err()
                .code,
            RefusalCode::StaleRef
        );
    }
}

#[test]
fn saving_drops_only_as_many_old_models_as_needed() {
    let _home = LegacyHome::new();
    let app = AppId {
        pid: 42,
        started_ms: 1,
        name: "Fixture".into(),
        bundle_id: None,
    };
    let directory = state_root::legacy_directory(&state_root::configured().unwrap());
    let file = state_root::app_file(&directory, &app);
    let mut state = LegacyAppState::load(&file).unwrap();
    state.history.push(model(&app, 1, MAX_STATE_BYTES as usize));
    state.history.push(model(&app, 2, 0));
    state.history.push(model(&app, 3, 0));
    state.save(&file).unwrap();
    assert_eq!(state.history.latest().unwrap().version, 3);
    assert!(matches!(
        state.history.changes_since(1),
        crate::ChangesSince::Gone
    ));
    assert!(matches!(
        state.history.changes_since(2),
        crate::ChangesSince::Changes(_)
    ));
    let reloaded = LegacyAppState::load(&file).unwrap();
    assert_eq!(reloaded.history, state.history);
    assert!(!reloaded.table.knows(NodeId(1)));
}
