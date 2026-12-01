use super::*;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, window},
    legacy_engine::LegacyEngine,
    legacy_home::LegacyHome,
};
use crate::{Change, ChangesSince, Deadline, Engine};

#[test]
fn partial_live_records_bind_new_windows_and_keep_missing_windows() {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let before = engine.model(&app, None, &deadline).unwrap();

    engine.with_state(&app, deadline, |live, state, _| {
        let model = bind_after_action(
            live,
            state,
            vec![AccessibilityWindow {
                info: window("w-3", "New document", true),
                surface_kind: None,
            }],
        )?;
        assert!(cg_truncated(&model));
        let new = model.windows.iter().find(|window| window.title == "New document").unwrap();
        assert_eq!(state.window_id(new.id), Some("w-3"));
        let ChangesSince::Changes(changes) = state.history.changes_since(before.version) else {
            panic!("expected changes");
        };
        assert!(matches!(changes.records.first(), Some(Change::WindowOpened { window }) if window == new));
        assert!(!changes.records.iter().any(|change| matches!(change, Change::WindowClosed { .. })));
        Ok(())
    }).unwrap();
}
